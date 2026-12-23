//! eess-py-native parses one file (plan 0686, task 1), and the answers its recorded cases cannot
//! pin: where a case is a known difference (`conformance/cases/py-parse/*/known-differences.json`),
//! the runner accepts any answer that differs from CPython's, so the place and the kind of eess-py's
//! own answer are pinned here, at the public `parse`.
#![expect(
    clippy::panic,
    reason = "an integration test: its helper outside #[test] functions stops the test on an answer it does not expect"
)]

use eess_py_native::{Declined, Parse, PyVersion, parse};

fn syntax_error(source: &str) -> (String, u32) {
    match parse(source, PyVersion::Py314) {
        Parse::SyntaxError { message, offset } => (message, offset),
        other => panic!("not a syntax error: {other:?}"),
    }
}

#[test]
fn a_python_file_parses_as_a_module_of_its_top_level_statements() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/one.py");
    let source = std::fs::read_to_string(path).unwrap();
    // The docstring, two imports, a function, a class and the `if __name__` block.
    assert_eq!(
        parse(&source, PyVersion::Py314),
        Parse::Module { statements: 6 }
    );
}

#[test]
fn a_source_that_does_not_parse_gives_its_first_syntax_error_and_where_it_starts() {
    // The second `=` of line 2: the bytes before it are `x = 1\n` (6) and `y = ` (4). The words are
    // the parser's own (bug 0860).
    assert_eq!(
        syntax_error("x = 1\ny = = 2\n"),
        ("Expected an expression".to_owned(), 10)
    );
}

#[test]
fn a_lexical_error_that_is_no_tokenizer_limit_is_the_first_syntax_error() {
    // An unterminated string, from the quote on, in CPython's words (task 7).
    assert_eq!(
        syntax_error("x = 'abc\n"),
        (
            "unterminated string literal (detected at line 1)".to_owned(),
            4
        )
    );
}

#[test]
fn a_syntax_error_before_a_line_nested_past_the_guard_is_reported_not_declined() {
    // `syntax-error-then-deep-line` in the nesting cases.
    let source = format!("x = = 1\ny = {}1\n", "-".repeat(150));
    assert_eq!(syntax_error(&source).1, 4);
}

#[test]
fn a_syntax_error_before_a_refused_form_is_reported() {
    // `syntax-error-then-try-else` in the forms cases.
    let source = "x = = 1\n\ntry:\n    pass\nelse:\n    pass\nfinally:\n    pass\n";
    assert_eq!(syntax_error(source).1, 4);
}

#[test]
fn an_invalid_target_before_its_value_nested_past_the_guard_is_reported_by_place() {
    // `invalid-target-then-deep-value`: the parser meets the guard inside the value first, and
    // records the target's error after it; the target's comes first in the source.
    let source = format!("1 = {}1\n", "-".repeat(150));
    assert_eq!(syntax_error(&source).1, 0);
}

#[test]
fn a_tokenizer_limit_after_a_line_nested_past_the_guard_is_cpythons_syntax_error() {
    // `limit-after-too-complex-line`: CPython stops at the first line, too complex to parse, which
    // no depth eess-py counts can tell from a line CPython parses (spike 0687), so the limit's
    // syntax error on line 2 is eess-py's answer: a failure either way.
    let first = format!("x = {}1\n", "-".repeat(7_000));
    let source = format!("{first}y = {}1{}\n", "(".repeat(201), ")".repeat(201));
    let (message, offset) = syntax_error(&source);
    assert_eq!(message, "too many nested parentheses");
    assert!(usize::try_from(offset).unwrap() > first.len());
    assert_eq!(
        parse(&first, PyVersion::Py314),
        Parse::Declined {
            reason: Declined::NestedTooDeeply
        }
    );
}
