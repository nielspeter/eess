//! eess-py-native parses one file (plan 0686, task 1). The recorded parse cases, CPython's answers,
//! come with the parse runner (task 10).

use eess_py_native::{Parse, PyVersion, parse};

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
    let Parse::SyntaxError { message, offset } = parse("x = 1\ny = = 2\n", PyVersion::Py314) else {
        panic!("`y = = 2` parsed");
    };
    // The second `=` of line 2: the bytes before it are `x = 1\n` (6) and `y = ` (4).
    assert_eq!(offset, 10);
    assert!(!message.is_empty());
}

#[test]
fn a_lexical_error_that_is_no_tokenizer_limit_is_the_parsers_first_syntax_error() {
    // An unterminated string, from the quote on: an error of Ruff's lexer, in Ruff's words (CPython's
    // come with the parse cases, task 10).
    let Parse::SyntaxError { message, offset } = parse("x = 'abc\n", PyVersion::Py312) else {
        panic!("an unterminated string parsed");
    };
    assert_eq!(offset, 4);
    assert!(!message.contains("too many"));
}
