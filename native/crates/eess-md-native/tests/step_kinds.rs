//! The kind of each step of eess-md's builders, as this engine reads it: a filter, a condition, or either by where it
//! stands (`dual`). `steps.json` holds them, written here from the engine's own reading, for the description of the
//! rule-writing API (`native/api/eess-md.json`, plan 0686, task 82): a TypeScript builder's body does not say it, and a
//! host whose builder has one class for each place in a rule's sentence is generated from it.
//!
//! `EESS_MD_WRITE_STEPS=1` writes `steps.json`, on purpose, after a change to a step.
#![expect(
    clippy::panic,
    reason = "an integration test: what it cannot read stops it"
)]

use std::path::Path;

use eess_md_native::corpus_load::{Options, corpus_from_text};
use eess_md_native::link_rule::MdCorpus;
use eess_md_native::queries::rule_sentence;
use serde_json::{Value, json};

/// A step class, the calls that start it, and its own steps with arguments each takes.
type Builder = (&'static str, Vec<Value>, Vec<(&'static str, Value)>);

/// Each step class of `packages/md/src/builders`: the calls that start it, and each step of its own with
/// arguments it takes.
fn builders() -> Vec<Builder> {
    let re = |source: &str| json!({ "regex": source, "flags": "" });
    let step = |name: &str, args: Value| json!({ "name": name, "args": args });
    let over = |name: &str| step(name, json!([{ "corpus": "c" }]));
    let with = |name: &str, options: Value| step(name, json!([{ "corpus": "c" }, options]));
    let key = json!({ "host": 0, "as": "function" });
    let field = json!({ "label": "State", "forms": ["bold"] });
    let parsed = json!({ "parsed": {
        "corpus": "c", "language": "mermaid", "parser": { "name": "p", "version": "1" }, "failure": null, "blocks": [],
    } });
    let mentions = with(
        "mentions",
        json!({ "pattern": re("(?<name>a)(?<path>b)"), "keepBackticks": true }),
    );
    let every = vec![
        over("docs"),
        over("links"),
        over("pointers"),
        over("sections"),
        over("taskItems"),
        mentions.clone(),
        with("rows", json!({ "columns": { "a": re("a") } })),
        with("terms", json!({ "label": re("a") })),
        with("fields", field.clone()),
    ];
    vec![
        (
            "CodeBlockRuleBuilder",
            vec![step("codeBlocks", json!([parsed]))],
            vec![
                ("resideInFile", json!(["a.md"])),
                ("resideInFolder", json!(["a/**"])),
                ("notExist", json!([])),
                ("parse", json!([])),
            ],
        ),
        ("CorpusRuleBuilder", every, vec![("notExist", json!([]))]),
        (
            "DocsRuleBuilder",
            vec![over("docs")],
            vec![
                ("resideInFolder", json!(["a/**"])),
                ("resideInFile", json!(["a.md"])),
                ("haveNameMatching", json!([re("a")])),
                ("haveSection", json!(["A"])),
                ("haveField", json!([field])),
                ("haveTitle", json!([])),
                ("haveTable", json!([{ "columns": [re("a")] }])),
                ("beUniqueBy", json!([key, "key"])),
                (
                    "agreeWithFolder",
                    json!([{
                        "field": field, "groups": [{ "values": ["Done"], "folders": ["done/**"] }], "direction": "both",
                    }]),
                ),
                (
                    "agreeWithPath",
                    json!([{ "path": re("(?<value>a)"), "title": re("(?<value>a)") }]),
                ),
            ],
        ),
        (
            "LinkRuleBuilder",
            vec![over("links")],
            vec![
                ("areInternal", json!([])),
                ("areExternal", json!([])),
                ("areLabelled", json!(["A"])),
                ("areInSection", json!(["A"])),
                ("resolve", json!([])),
                ("haveLiveTargets", json!([])),
                ("beLinkedBack", json!([])),
            ],
        ),
        (
            "MentionRuleBuilder",
            vec![mentions],
            vec![
                ("resideInFile", json!(["a.md"])),
                ("resideInFolder", json!(["a/**"])),
                ("beLinked", json!([])),
                ("appearInTheCitedFile", json!([])),
            ],
        ),
        (
            "PointerRuleBuilder",
            vec![over("pointers")],
            vec![
                ("areLive", json!([])),
                ("areFrozen", json!([])),
                ("resolve", json!([])),
            ],
        ),
        (
            "SectionRuleBuilder",
            vec![over("sections")],
            vec![
                ("areNamed", json!(["A"])),
                ("areAtDepth", json!([2])),
                ("areInSection", json!(["A"])),
                ("haveSubsection", json!(["A"])),
                ("haveTable", json!([{ "columns": [re("a")] }])),
                ("haveContent", json!([])),
                ("haveCodeBlock", json!([])),
                ("haveListItem", json!([])),
                ("haveLink", json!([])),
                ("haveCodePointer", json!([])),
            ],
        ),
        (
            "TaskItemRuleBuilder",
            vec![over("taskItems")],
            vec![
                ("areOpen", json!([])),
                ("areChecked", json!([])),
                ("haveTextMatching", json!([re("a")])),
            ],
        ),
        (
            "TermRuleBuilder",
            vec![
                with("terms", json!({ "label": re("a") })),
                with("fields", field),
            ],
            vec![
                ("resideInFile", json!(["a.md"])),
                ("resolveAgainst", json!([re("a")])),
                ("beUniqueBy", json!([key, "key"])),
            ],
        ),
    ]
}

/// What `step` is after `place` in the rule `head` starts: the rule's sentence says it, `that …` of a filter and
/// `should …` of a condition.
fn read_as(head: &Value, place: &str, step: &Value, corpus: &MdCorpus) -> &'static str {
    let chain = [
        head.clone(),
        json!({ "name": place, "args": [] }),
        step.clone(),
    ];
    let sentence = rule_sentence(&chain, Some(corpus), &eess_kernel::words::TYPESCRIPT)
        .unwrap_or_else(|why| panic!("{step} after {place}(): {why}"));
    match sentence.split(' ').next() {
        Some("that") => "filter",
        Some("should") => "condition",
        _ => panic!("{step} after {place}() adds nothing: `{sentence}`"),
    }
}

#[test]
fn each_steps_kind_is_the_engines_own_reading_of_it() {
    let loaded = corpus_from_text(
        &[("a.md".to_owned(), "# A\n".to_owned())],
        None,
        &Options::default(),
    )
    .unwrap();
    let corpus = MdCorpus::new(&loaded, Box::new(|_: &str| None)).unwrap();
    let mut steps = Vec::new();
    for (class, heads, own) in builders() {
        for (name, args) in own {
            let step = json!({ "name": name, "args": args });
            let mut kinds: Vec<&str> = heads
                .iter()
                .map(|head| {
                    match (
                        read_as(head, "that", &step, &corpus),
                        read_as(head, "should", &step, &corpus),
                    ) {
                        (selects, asks) if selects == asks => selects,
                        ("filter", "condition") => "dual",
                        (selects, asks) => panic!(
                            "{class}.{name}() is a {selects} before should() and a {asks} after it"
                        ),
                    }
                })
                .collect();
            kinds.dedup();
            let [kind] = kinds[..] else {
                panic!("{class}.{name}() is {kinds:?}, by the rule it is in")
            };
            steps.push(json!({ "class": class, "name": name, "kind": kind }));
        }
    }
    let written = format!(
        "{}\n",
        serde_json::to_string_pretty(&json!({ "steps": steps })).unwrap()
    );
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("steps.json");
    if std::env::var_os("EESS_MD_WRITE_STEPS").is_some() {
        std::fs::write(&path, &written).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        written,
        "steps.json is not what the engine reads: run with EESS_MD_WRITE_STEPS=1 after changing a step on purpose"
    );
}
