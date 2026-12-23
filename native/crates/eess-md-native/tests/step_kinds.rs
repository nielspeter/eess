//! The kind of each step of eess-md's builders, as this engine reads it (`native/conformance/replay/kinds.rs`), which
//! `steps.json` holds for the description of the rule-writing API (`native/api/eess-md.json`).
#![expect(
    clippy::panic,
    reason = "an integration test: what it cannot read stops it"
)]

#[path = "../../../conformance/replay/kinds.rs"]
mod kinds;

use eess_md_native::corpus_load::{Options, corpus_from_text};
use eess_md_native::link_rule::MdCorpus;
use eess_md_native::queries::rule_sentence;
use serde_json::{Value, json};

/// Each step class of `packages/md/src/builders`: the calls that start it, and each step of its own with
/// arguments it takes.
fn builders() -> Vec<kinds::Builder> {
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

#[test]
fn each_steps_kind_is_the_engines_own_reading_of_it() {
    let loaded = corpus_from_text(
        &[("a.md".to_owned(), "# A\n".to_owned())],
        None,
        &Options::default(),
    )
    .unwrap();
    let corpus = MdCorpus::new(&loaded, Box::new(|_: &str| None)).unwrap();
    kinds::hold(env!("CARGO_MANIFEST_DIR"), builders(), &|chain| {
        rule_sentence(chain, Some(&corpus), &eess_kernel::words::TYPESCRIPT)
    });
}
