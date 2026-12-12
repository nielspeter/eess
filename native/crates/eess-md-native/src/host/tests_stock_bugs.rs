//! The stock eess-md bugs filed on eess's `main` after 8595143 that the native release fixes
//! (finding 6118): each test is the correct answer, where stock 8595143 answers otherwise.
use serde_json::{Value, json};

use super::Host;
use super::tests_reads::{link_of, rule};
use crate::cmd::serve::Link;

/// Each finding as `(element, message)`, once the rule was judged.
fn findings(answer: &Value) -> Vec<(String, String)> {
    super::tests_reads::findings(answer)
        .into_iter()
        .map(|[_, _, element, _, message]| (element, message))
        .collect()
}

/// Eess bug 0681's three headings, each seen as "Context", and one that is not.
const MARKED: [(&str, &str); 4] = [
    ("a.md", "# A\n\n## <a id=\"ctx\"></a>Context\n\nx\n"),
    ("b.md", "# B\n\n## `Context`\n\nx\n"),
    ("c.md", "# C\n\n## Context <!-- note -->\n\nx\n"),
    ("d.md", "# D\n\n## `Contexts`\n\nx\n"),
];

/// Eess bug 0681: a heading written with markup is the section a reader sees, for `haveSection`.
/// Stock 8595143 reports `missing section "Context"` for a.md, b.md and c.md as well.
#[test]
fn a_heading_written_with_markup_is_the_section_a_reader_sees() {
    let mut link = link_of(&MARKED);
    let answer = link.answer(&rule(json!([
        { "name": "docs", "args": [{ "corpus": "t1" }] }, { "name": "should", "args": [] },
        { "name": "haveSection", "args": ["Context"] }, { "name": "rule", "args": [{ "id": "t/s" }] }
    ])));
    assert_eq!(
        findings(&answer),
        [(
            "d.md".to_string(),
            "missing section \"Context\"".to_string()
        )]
    );
}

/// Eess bug 0681's false pass: `sections().that().areNamed('Context').should().notExist()` finds
/// each of the three; stock 8595143 examines none and passes. A name as written still answers.
#[test]
fn are_named_finds_a_section_written_with_markup() {
    let mut link = link_of(&MARKED);
    let named = |link: &mut Link, name: &str| {
        let answer = link.answer(&rule(json!([
            { "name": "sections", "args": [{ "corpus": "t1" }] }, { "name": "that", "args": [] },
            { "name": "areNamed", "args": [name] }, { "name": "should", "args": [] },
            { "name": "notExist", "args": [] }, { "name": "rule", "args": [{ "id": "t/n" }] }
        ])));
        let mut files: Vec<String> = findings(&answer).into_iter().map(|(e, _)| e).collect();
        files.sort();
        files
    };
    assert_eq!(named(&mut link, "Context").len(), 3);
    assert_eq!(named(&mut link, "`Context`").len(), 1);
    assert_eq!(named(&mut link, "`Contexts`").len(), 1);
}

/// Eess bug 0681 through `areInSection`: a section under a heading written with markup is in the
/// section a reader sees.
#[test]
fn are_in_section_reads_the_heading_a_reader_sees() {
    let mut link = link_of(&[("a.md", "# A\n\n## `Context`\n\n### Inner\n\nx\n")]);
    let answer = link.answer(&rule(json!([
        { "name": "sections", "args": [{ "corpus": "t1" }] }, { "name": "that", "args": [] },
        { "name": "areInSection", "args": ["Context"] }, { "name": "should", "args": [] },
        { "name": "notExist", "args": [] }, { "name": "rule", "args": [{ "id": "t/i" }] }
    ])));
    assert_eq!(findings(&answer).len(), 1, "{answer}");
}

/// The views of the mentions a host's predicate is asked about, for a rule over eess bug 0679's
/// text read with `keepBackticks` as given.
fn mention_views(keep: bool) -> Vec<Value> {
    let mut link = link_of(&[
        ("docs/a.md", "Ref [`ADR-0016`][r] link.\n\n[r]: x.md\n"),
        ("x.md", "# x\n"),
    ]);
    let rule = rule(json!([
        { "name": "mentions", "args": [{ "corpus": "t1" },
            { "pattern": { "regex": "(?<n>ADR-\\d{4})", "flags": "g" }, "keepBackticks": keep }] },
        { "name": "that", "args": [] },
        { "name": "satisfy", "args": [{ "host": 0, "description": "n in code" }] },
        { "name": "should", "args": [] }, { "name": "notExist", "args": [] },
        { "name": "rule", "args": [{ "id": "t/p" }] }
    ]));
    let asked = std::cell::RefCell::new(Vec::new());
    let mut call = |call: &str| -> Result<String, String> {
        let call: Value = serde_json::from_str(call).map_err(|e| e.to_string())?;
        let elements = call["elements"].as_array().cloned().unwrap_or_default();
        let answer = json!({ "values": elements.iter().map(|_| false).collect::<Vec<_>>() });
        asked.borrow_mut().extend(elements);
        Ok(answer.to_string())
    };
    let host = Host::new(&mut call);
    let judged = link.answer_with(&rule, Some(&host));
    assert_eq!(judged["judged"], true, "{judged}");
    asked.into_inner()
}

/// Eess bug 0679: an unread mention of a reading that keeps backticks is shown to a predicate
/// with `keepBackticks`, so the host makes its `codeGroups` unknown (the getter that throws, as
/// `inCode`'s does) and a predicate that reads it cannot judge it; stock 8595143 shows it with no
/// `codeGroups`, so a predicate that requires a group in code reads `undefined`, decides the
/// mention out, and the rule passes. A reading without `keepBackticks` has no `codeGroups` on any
/// mention, so its unread view is as before.
#[test]
fn an_unread_mention_of_a_backtick_reading_says_its_code_groups_are_unknown() {
    let kept = mention_views(true);
    let unread: Vec<&Value> = kept.iter().filter(|v| v["$unread"] == true).collect();
    assert!(!unread.is_empty(), "{kept:?}");
    assert!(
        unread.iter().all(|v| v["keepBackticks"] == true),
        "{kept:?}"
    );
    let plain = mention_views(false);
    let unread: Vec<&Value> = plain.iter().filter(|v| v["$unread"] == true).collect();
    assert!(!unread.is_empty(), "{plain:?}");
    assert!(
        unread.iter().all(|v| v.get("keepBackticks").is_none()),
        "{plain:?}"
    );
}
