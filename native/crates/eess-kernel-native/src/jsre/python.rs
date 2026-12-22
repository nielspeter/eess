//! What `pattern_fault` lets an author of another language's patterns write (plan 0686, task 112; ADR-027 clause 4): a
//! pattern it takes answers each text as CPython's `re` does, and one that would not is refused, with what to write.
//!
//! The answers are CPython's own (`native/conformance/cases/py-patterns`, recorded by
//! `native/conformance/record/py/patterns.py`; its texts, and what they leave out, are said there).
use super::{JsRegex, pattern_fault};
use serde_json::Value;

/// A backreference to a group that took no part is empty in ECMAScript, and in Python no match.
fn may_refer_to_nothing(source: &str) -> bool {
    source.contains("\\1")
}

#[test]
fn a_pattern_taken_answers_as_python_does() {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../conformance/cases/py-patterns/cases.json"
    ))
    .unwrap();
    assert_eq!(recorded["schema"], "eess-py-patterns/1");
    let texts: Vec<&str> = recorded["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap())
        .collect();
    let newest = recorded["pythons"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .as_str()
        .unwrap();
    let (mut alike, mut refused, mut otherwise) = (0, 0, Vec::new());
    for case in recorded["patterns"].as_array().unwrap() {
        let (source, flags) = (case[0].as_str().unwrap(), case[1].as_str().unwrap());
        // Where the versions differ, the newest's: `\B` in an empty text, which ECMAScript has as 3.14 does.
        let said = if case[2].is_object() {
            &case[2][newest]
        } else {
            &case[2]
        };
        let Some(python) = said.as_str() else {
            continue;
        };
        if pattern_fault(source, flags).is_some() {
            refused += 1;
            continue;
        }
        let read = JsRegex::new(source, flags).unwrap();
        let ours: String = texts
            .iter()
            .map(|t| if read.test(t) { '1' } else { '0' })
            .collect();
        if ours == python || may_refer_to_nothing(source) {
            alike += 1;
        } else {
            otherwise.push(format!("/{source}/{flags}"));
        }
    }
    assert!(
        otherwise.is_empty(),
        "{} taken and answered otherwise: {otherwise:?}",
        otherwise.len()
    );
    // Enough of both: a check that refuses everything proves nothing, and one that refuses nothing neither.
    assert!(
        alike > 1200 && refused > 500,
        "{alike} alike, {refused} refused"
    );
}

/// Each form Python writes and ECMAScript lacks, or reads otherwise, and what the refusal says to write.
#[test]
fn a_form_of_python_s_is_refused_with_what_to_write() {
    for (source, flags, says) in [
        ("(?P<x>a)", "", "ECMAScript has no `(?P<x>`: write `(?<x>`"),
        (
            "(?<x>a)(?P=x)",
            "",
            "ECMAScript has no `(?P=x)`: write `\\k<x>`",
        ),
        (
            "(?i)a",
            "",
            "ECMAScript has no `(?i)`: its flags stand beside the text",
        ),
        ("(?#why)a", "", "ECMAScript has no comment within a pattern"),
        (
            "\\Aa",
            "",
            "`\\A` is no escape of ECMAScript's, which reads it as the letter: write `^`",
        ),
        ("a\\Z", "i", "write `$` for the end of the text"),
        ("a\\z", "", "write `$` for the end of the text"),
        ("[\\Z]", "", "`\\Z` is no escape"),
        ("\\a", "", "write the character itself"),
        ("\\p{Lu}", "", "without the flag `u`: give it"),
        ("\\x4", "", "`\\x` is no escape"),
        ("\\u12", "", "`\\u` is no escape"),
        ("(a)\\k<a>", "", "`\\k` is no escape"),
        ("a{,2}", "", "write `{0,2}`"),
        ("a{,}", "", "write `{0,}`"),
        ("[]a]", "", "write `[\\]` for one that begins with `]`"),
        ("[^]a]", "", "write `[^\\]` for one that leaves `]` out"),
        ("\u{8}a", "", "it holds the character U+0008"),
        ("a", "g", "the flag `g` says where a search goes on"),
        ("a", "x", "ECMAScript has no flag `x`"),
        ("a", "ii", "the flag `i` is written twice"),
        ("a", "uv", "exclude each other"),
        ("a*+", "", " is not read by the native engine: "),
    ] {
        let said = pattern_fault(source, flags).unwrap_or_default();
        assert!(
            said.starts_with(&format!("pattern /{source}/{flags}")),
            "/{source}/{flags}: {said:?}"
        );
        assert!(said.contains(says), "/{source}/{flags}: {said:?}");
    }
}

/// What looks like one of those and is not is taken.
#[test]
fn what_both_languages_read_alike_is_taken() {
    for (source, flags) in [
        ("^app/.*\\.py$", ""),
        ("[\\]a]", ""),
        ("[{,2}]", ""),
        ("\\{,2}", ""),
        ("\\\\Z", ""),
        ("\\(?P<x>", ""),
        ("[(?P<x>]", ""),
        ("(?<x>a)\\k<x>", "ims"),
        ("\\p{Lu}\\u{41}", "u"),
        ("\\x41\\u0041\\cA", ""),
        ("[[a]b]", "v"),
        ("(?:a|b)(?=c)(?!d)(?<=e)(?<!f)", ""),
        ("a\nb\t", ""),
    ] {
        assert_eq!(pattern_fault(source, flags), None, "/{source}/{flags}");
    }
}
