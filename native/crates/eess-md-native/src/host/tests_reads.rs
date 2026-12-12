//! What the readers took of a recorded plan that they declined before (finding 4860): a glob
//! predicate handed more arguments than its glob, a `haveField` `oneOf` that is a vocabulary, and a
//! predicate given to `satisfy()` after `mentions(…).should()`. Each answer is stock eess-md's
//! (eess main 8595143) on the same texts, as `.violations()` returned it; a text corpus's file is
//! named by its content, so the file is left out of the comparison.
use serde_json::{Value, json};

use super::Host;
use crate::cmd::serve::Link;

/// A link holding the corpus `t1` of these texts.
pub(super) fn link_of(texts: &[(&str, &str)]) -> Link {
    let mut link = Link::new(eess_kernel::Invocation::default());
    let documents: Vec<Value> = texts.iter().map(|(p, t)| json!([p, false, t])).collect();
    let paths: Vec<&str> = texts.iter().map(|(p, _)| *p).collect();
    let by_path: serde_json::Map<String, Value> = texts
        .iter()
        .map(|(p, t)| ((*p).to_string(), json!(t)))
        .collect();
    let loaded = link.answer(&json!({ "op": "corpus", "id": "t1", "root": "/__eess_text_corpus__/t",
        "documents": documents, "fileIndex": paths, "roots": paths, "ignore": [], "texts": by_path }));
    assert_eq!(loaded["ok"], true, "{loaded}");
    link
}

pub(super) fn rule(chain: Value) -> Value {
    json!({ "op": "judge", "kind": "rule", "unfiltered": true, "plan": { "chain": chain } })
}

fn call(name: &str, args: Value) -> Value {
    json!({ "chain": [{ "name": name, "args": args }] })
}

/// Each finding as `[rule, ruleId, element, line, message]`, once the rule was judged.
pub(super) fn findings(answer: &Value) -> Vec<[String; 5]> {
    assert_eq!(answer["judged"], true, "{answer}");
    answer["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let s = |k: &str| match &f[k] {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            [
                s("rule"),
                s("ruleId"),
                s("element"),
                s("line"),
                s("message"),
            ]
        })
        .collect()
}

fn row(rule: &str, id: &str, element: &str, line: u64, message: &str) -> [String; 5] {
    [
        rule.to_string(),
        id.to_string(),
        element.to_string(),
        line.to_string(),
        message.to_string(),
    ]
}

/// `resideInFolder('a/**', 0, ['a/**'])`, as `globs.map(resideInFolder)` calls it: the arguments
/// past the glob are dropped, as JavaScript drops them. Before, the rule was declined
/// (`resideInFolder()` with arguments this reader does not take, finding 1403).
#[test]
fn a_glob_predicate_ignores_the_arguments_past_its_glob() {
    let mut link = link_of(&[("a/x.md", "# X\n\nbody\n"), ("b/y.md", "# Y\n")]);
    let reside = call("resideInFolder", json!(["a/**", 0, ["a/**"]]));
    let answer = link.answer(&rule(json!([
        { "name": "docs", "args": [{ "corpus": "t1" }] }, { "name": "that", "args": [] },
        { "name": "satisfy", "args": [reside] }, { "name": "should", "args": [] },
        { "name": "haveSection", "args": ["Status"] }, { "name": "rule", "args": [{ "id": "t/reside" }] }
    ])));
    assert_eq!(
        findings(&answer),
        [row(
            "that reside in folder a/** should have section \"Status\"",
            "t/reside",
            "a/x.md",
            1,
            "missing section \"Status\""
        )]
    );
}

const STATUS: [(&str, &str); 4] = [
    ("a.md", "# A\n\n**Status:** Open\n"),
    ("b.md", "# B\n\n**Status:** banana\n"),
    ("c.md", "# C\n\nno status\n"),
    ("d.md", "# D\n\n**Status:** CLOSED\n"),
];

/// The host of the vocabulary tests: the caller's `normalize`, `(v) => v.toLowerCase()`.
fn lowercasing(text: &str) -> Result<String, String> {
    let c: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let values: Vec<Value> = c["args"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|args| json!(args[0].as_str().unwrap_or("").to_lowercase()))
        .collect();
    Ok(json!({ "values": values }).to_string())
}

/// `haveField({ label, forms, oneOf: { terms: new Set([…]), normalize } })`, a vocabulary the caller
/// made as data, in both positions: `normalize` is called back on each value, never on the terms,
/// and the message counts the set's terms. Before, both rules were declined (a `oneOf` that is not
/// a pattern).
#[test]
fn a_have_field_one_of_made_as_data_is_a_vocabulary() {
    let mut link = link_of(&STATUS);
    let mut host = lowercasing;
    let host = Host::new(&mut host);
    let normalize = json!({ "host": 0, "as": "function", "description": "", "source": "(v) => v.toLowerCase()" });
    let spec = json!({ "label": "Status", "forms": ["bold"],
        "oneOf": { "terms": { "set": ["open", "closed"] }, "normalize": normalize } });
    let condition = link.answer_with(
        &rule(json!([
            { "name": "docs", "args": [{ "corpus": "t1" }] }, { "name": "should", "args": [] },
            { "name": "haveField", "args": [spec] }, { "name": "rule", "args": [{ "id": "t/vocab" }] }
        ])),
        Some(&host),
    );
    let says = "should have a Status field in the vocabulary";
    assert_eq!(
        findings(&condition),
        [
            row(
                says,
                "t/vocab",
                "b.md:3",
                3,
                "'banana' (Status, line 3) does not resolve against the vocabulary (2 terms)"
            ),
            row(
                says,
                "t/vocab",
                "c.md",
                1,
                "no Status field (read as bold); it carries no wrapped label"
            ),
        ]
    );
    let predicate = link.answer_with(
        &rule(json!([
            { "name": "docs", "args": [{ "corpus": "t1" }] }, { "name": "that", "args": [] },
            { "name": "satisfy", "args": [call("not", json!([call("predicateHaveField", json!([spec]))]))] },
            { "name": "should", "args": [] }, { "name": "notExist", "args": [] },
            { "name": "rule", "args": [{ "id": "t/vocab-p" }] }
        ])),
        Some(&host),
    );
    let says = "that not (have a Status field in the vocabulary) should not exist";
    assert_eq!(
        findings(&predicate),
        [
            row(says, "t/vocab-p", "b.md", 1, "b.md should not exist"),
            row(says, "t/vocab-p", "c.md", 1, "c.md should not exist"),
        ]
    );
}

/// `haveField({ …, oneOf: vocabulary(c, { terms }) })`: the vocabulary is read from the corpus it
/// names, its terms trimmed (no `normalize`). Before, declined as the data form was.
#[test]
fn a_have_field_one_of_made_by_vocabulary_is_read_from_its_corpus() {
    let mut link = link_of(&STATUS);
    let vocabulary = call(
        "vocabulary",
        json!([{ "corpus": "t1" }, { "terms": ["Open", "banana"] }]),
    );
    let answer = link.answer(&rule(json!([
        { "name": "docs", "args": [{ "corpus": "t1" }] }, { "name": "should", "args": [] },
        { "name": "haveField", "args": [{ "label": "Status", "forms": ["bold"], "oneOf": vocabulary }] },
        { "name": "rule", "args": [{ "id": "t/vocab-c" }] }
    ])));
    let says = "should have a Status field in the vocabulary";
    assert_eq!(
        findings(&answer),
        [
            row(
                says,
                "t/vocab-c",
                "c.md",
                1,
                "no Status field (read as bold); it carries no wrapped label"
            ),
            row(
                says,
                "t/vocab-c",
                "d.md:3",
                3,
                "'CLOSED' (Status, line 3) does not resolve against the vocabulary (2 terms)"
            ),
        ]
    );
}

/// What the kernel adds to every assertion-less finding's advice.
const GATE: &str = " (`.expectNonEmpty()` also satisfies this gate, but asserts only that the corpus is non-empty — it is not a substitute for the condition you meant.) This finding cannot be suppressed: not by .warn(), .asSeverity('warn'), .excluding(), a `// eess-exclude` comment, a baseline, or diff-aware mode. A preset's overrides: { id: 'off' } does remove it, by deleting the rule entirely — that is not a suppression, it is a permanent decision that never expires.";

/// `mentions(…).should().satisfy(<predicate>)`: a predicate is a filter wherever `satisfy()` is
/// given it, so after `.should()` it is misplaced and the rule asserts nothing (bug 0155), with or
/// without a condition after it; the finding's advice says which. Before, both rules were declined
/// (a condition given to `satisfy()` after `.should()` that this reader does not build).
#[test]
fn a_predicate_after_mentions_should_is_misplaced() {
    let mut link = link_of(&[("a.md", "# A\n\nSee PLAN-1 and PLAN-2.\n")]);
    let mut host = |text: &str| -> Result<String, String> {
        let c: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let values: Vec<bool> = c["elements"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| m["text"] == "PLAN-1")
            .collect();
        Ok(json!({ "values": values }).to_string())
    };
    let host = Host::new(&mut host);
    let reached = json!({ "host": 0, "description": "are reached", "as": "predicate" });
    let mentions = json!({ "name": "mentions", "args": [{ "corpus": "t1" }, { "pattern": { "regex": "PLAN-\\d+", "flags": "g" } }] });
    // The receipt's finding, before the kernel's filters: about the rule, and past every filter,
    // as `assertionLessViolation` makes it (`line: 0`, its own keys: finding 5474).
    let asserts_nothing = |id: &str| {
        [
            id.to_string(),
            "null".to_string(),
            id.to_string(),
            "0".to_string(),
            format!(
                "Rule '{id}' selects subjects but asserts nothing about them, so it cannot fail and certifies nothing."
            ),
        ]
    };
    let alone = link.answer_with(
        &rule(json!([mentions, { "name": "should", "args": [] },
            { "name": "satisfy", "args": [reached] }, { "name": "rule", "args": [{ "id": "t/m1" }] }])),
        Some(&host),
    );
    assert_eq!(findings(&alone), [asserts_nothing("t/m1")]);
    assert_eq!(alone["findings"][0]["bypassFilters"], true, "{alone}");
    assert_eq!(
        alone["findings"][0]["suggestion"],
        format!(
            "This rule asserts nothing: \"are reached\" is a predicate, which filters subjects rather than asserting anything about them. Move it before .should(), then add a condition.{GATE}"
        )
    );
    let narrowed = link.answer_with(
        &rule(json!([mentions, { "name": "should", "args": [] },
            { "name": "satisfy", "args": [reached] }, { "name": "notExist", "args": [] },
            { "name": "rule", "args": [{ "id": "t/m2" }] }])),
        Some(&host),
    );
    assert_eq!(findings(&narrowed), [asserts_nothing("t/m2")]);
    assert_eq!(
        narrowed["findings"][0]["suggestion"],
        format!(
            "This rule's \"are reached\" is a predicate, which filters subjects rather than asserting anything about them, and it comes after .should() — so it narrowed the selection this rule's conditions are evaluated over, and if that narrowed it to nothing the conditions hold vacuously. Move it before .should(), where the filtering is explicit.{GATE}"
        )
    );
}

/// A held corpus scans a document for one pattern once (finding 4861): the second rule, select or
/// round that asks reads what the first found. Another pattern, or `keepBackticks`, is a scan of its
/// own.
#[test]
fn a_mention_scan_is_made_once_per_document_and_pattern() {
    use crate::handoff::mentions::Scanned;
    use crate::link_rule::{MdCorpus, Scan};
    let files = vec![
        ("a.md".to_string(), "# A\n\nPLAN-1\n".to_string()),
        ("b.md".to_string(), "# B\n\nPLAN-2\n".to_string()),
    ];
    let loaded =
        crate::corpus_load::corpus_from_text(&files, None, &crate::corpus_load::Options::default())
            .unwrap();
    let c = MdCorpus::new(&loaded, Box::new(|_: &str| None)).unwrap();
    let scan = |source: &str, keep: bool| Scan {
        source: source.to_string(),
        flags: "g".to_string(),
        keep,
    };
    let made = std::sync::atomic::AtomicUsize::new(0);
    let find = |d: usize, _: &crate::handoff::mentions::Phrasing| {
        let n = made.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Which document and which making: carried where the scan's refusal would be.
        Scanned {
            found: crate::handoff::mentions::Found::default(),
            first_empty: Some((d, n.to_string())),
        }
    };
    let found = |source: &str, keep: bool| -> Vec<(usize, String)> {
        c.scanned(&scan(source, keep), find)
            .iter()
            .filter_map(|s| s.first_empty.clone())
            .collect()
    };
    let first = found("PLAN-\\d+", false);
    assert_eq!(made.load(std::sync::atomic::Ordering::Relaxed), 2);
    assert_eq!(found("PLAN-\\d+", false), first);
    assert_eq!(made.load(std::sync::atomic::Ordering::Relaxed), 2);
    assert_eq!(first.iter().map(|f| f.0).collect::<Vec<_>>(), [0, 1]);
    found("PLAN-\\d+", true);
    found("BUG-\\d+", false);
    assert_eq!(made.load(std::sync::atomic::Ordering::Relaxed), 6);
}

/// Every scan of a document reads one running text, read from its tree for the first (finding
/// 5998): another pattern, or `keepBackticks`, is given the running text the first scan was.
#[test]
fn every_scan_of_a_document_reads_the_running_text_read_once() {
    use crate::handoff::mentions::{Phrasing, Scanned};
    use crate::link_rule::{MdCorpus, Scan};
    let files = vec![
        ("a.md".to_string(), "# A\n\nPLAN-1\n".to_string()),
        ("b.md".to_string(), "# B\n\nBUG-2\n".to_string()),
    ];
    let loaded =
        crate::corpus_load::corpus_from_text(&files, None, &crate::corpus_load::Options::default())
            .unwrap();
    let c = MdCorpus::new(&loaded, Box::new(|_: &str| None)).unwrap();
    let read = std::sync::Mutex::new(Vec::new());
    let find = |d: usize, phrasing: &Phrasing| {
        read.lock()
            .unwrap()
            .push((d, std::ptr::from_ref(phrasing).addr()));
        Scanned {
            found: crate::handoff::mentions::Found::default(),
            first_empty: None,
        }
    };
    for (source, keep) in [
        ("PLAN-\\d+", false),
        ("PLAN-\\d+", true),
        ("BUG-\\d+", false),
    ] {
        let scan = Scan {
            source: source.to_string(),
            flags: "g".to_string(),
            keep,
        };
        c.scanned(&scan, find);
    }
    let read = read.into_inner().unwrap();
    assert_eq!(read.len(), 6);
    for d in 0..2 {
        let at: Vec<usize> = read.iter().filter(|(e, _)| *e == d).map(|r| r.1).collect();
        assert_eq!(at.len(), 3);
        assert!(at.iter().all(|a| *a == at[0]), "document {d}: {at:?}");
    }
}

/// What a judgement keeps (`host::kept`, finding 4861) is made once for all its readings, and made
/// again by the next judgement; outside a judgement it is made each time.
#[test]
fn what_a_judgement_keeps_is_made_once_per_judgement() {
    let made = std::cell::Cell::new(0);
    let make = || -> Result<usize, ()> {
        made.set(made.get() + 1);
        Ok(made.get())
    };
    crate::host::open_frame();
    assert_eq!(*crate::host::kept("k".into(), make).unwrap(), 1);
    assert_eq!(*crate::host::kept("k".into(), make).unwrap(), 1);
    assert_eq!(*crate::host::kept("other".into(), make).unwrap(), 2);
    crate::host::close_frame();
    crate::host::open_frame();
    assert_eq!(*crate::host::kept("k".into(), make).unwrap(), 3);
    crate::host::close_frame();
    assert_eq!(*crate::host::kept("k".into(), make).unwrap(), 4);
    assert_eq!(*crate::host::kept("k".into(), make).unwrap(), 5);
}
