//! What `pattern_fault` lets an author of another language's patterns write (plan 0686, task 112; ADR-027 clause 4): a
//! pattern it takes answers each text as CPython's `re` does, and one that would not is refused, with what to write.
//!
//! The answers are CPython's own (`native/conformance/cases/py-patterns`, recorded by
//! `native/conformance/record/py/patterns.py`; its texts, and what they leave out, are said there).
use super::{JsRegex, pattern_fault};
use serde_json::Value;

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
        if ours == python {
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

/// What the builder's docstring (`pattern()` in `native/api/eess-py.json`) says is taken and read otherwise: each still is.
#[test]
fn what_the_docstring_says_is_read_otherwise_is() {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../conformance/cases/py-patterns/cases.json"
    ))
    .unwrap();
    let (mut more, mut less) = (0, 0);
    for case in recorded["beyond"].as_array().unwrap() {
        let [source, flags, text, python] = [0, 1, 2, 3].map(|at| case[at].as_str().unwrap());
        assert_eq!(pattern_fault(source, flags), None, "{case}");
        let ours = JsRegex::new(source, flags).unwrap().test(text);
        assert_eq!(ours, python == "0", "{case}: read alike now");
        *(if ours { &mut more } else { &mut less }) += 1;
    }
    assert_eq!((more, less), (18, 7), "that waive more, and less");
}

/// Each form Python writes and ECMAScript lacks, or reads otherwise, and what the refusal says to write.
#[test]
fn a_form_of_python_s_is_refused_with_what_to_write() {
    for (source, flags, says) in [
        ("(?P<x>a)", "", "ECMAScript has no `(?P<x>`: write `(?<x>`"),
        (
            "(?<x>a)(?P=x)",
            "",
            "`(?P=x)` refers back to a group, and ECMAScript takes an empty text",
        ),
        // What a waiver would match beyond Python's: a group that took no part, and one a loop empties.
        ("(a)?b\\1", "", "`\\1` refers back to a group"),
        ("(?:(a)|b)*\\1$", "", "`\\1` refers back to a group"),
        ("((0)?)?\\2A", "", "`\\2` refers back to a group"),
        ("(?<x>a)\\k<x>", "ims", "`\\k<x>` refers back to a group"),
        ("(a)\\12", "", "`\\12` refers back to a group"),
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
        ("\\Aa", "m", "write `^`, and leave out the flag `m`"),
        ("a\\Z", "im", "write `$`, and leave out the flag `m`"),
        ("a\\z", "", "write `$` for the end of the text"),
        ("[\\Z]", "", "`\\Z` is no escape"),
        ("\\a", "", "write the character itself"),
        ("\\p{Lu}", "", "without the flag `u`: give it"),
        ("\\x4", "", "`\\x` is no escape"),
        ("\\u12", "", "`\\u` is no escape"),
        ("a\\k", "", "`\\k` is no escape"),
        ("[\\k<a>]", "", "`\\k` is no escape"),
        ("a{,2}", "", "write `{0,2}`"),
        ("a{,}", "", "write `{0,}`"),
        ("[]a]", "", "write `[\\]` for one that begins with `]`"),
        ("[^]a]", "", "write `[^\\]` for one that leaves `]` out"),
        ("\u{8}a", "", "it holds the character U+0008"),
        ("(a)\u{1}", "", "it holds the character U+0001"),
        ("a", "g", "the flag `g` says where a search goes on"),
        (
            "a",
            "x",
            "ECMAScript has no flag `x`; a rule's pattern takes i, m, s, u and v",
        ),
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
        ("(?<x>a)", "ims"),
        ("[\\1]\\\\1", ""),
        ("\\p{Lu}\\u{41}", "u"),
        ("\\x41\\u0041\\cA", ""),
        ("[[a]b]", "v"),
        ("(?:a|b)(?=c)(?!d)(?<=e)(?<!f)", ""),
        ("a\nb\t", ""),
    ] {
        assert_eq!(pattern_fault(source, flags), None, "/{source}/{flags}");
    }
}
