//! eess-py-native parses one file (plan 0686, task 1). The recorded parse cases, CPython's answers,
//! come with the parse runner (task 10).

use eess_py_native::{Parse, parse};

#[test]
fn a_python_file_parses_as_a_module_of_its_top_level_statements() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/one.py");
    let source = std::fs::read_to_string(path).unwrap();
    // The docstring, two imports, a function, a class and the `if __name__` block.
    assert_eq!(parse(&source), Parse::Module { statements: 6 });
}

#[test]
fn a_source_that_does_not_parse_gives_its_first_syntax_error_and_where_it_starts() {
    let Parse::SyntaxError { message, offset } = parse("x = 1\ny = = 2\n") else {
        panic!("`y = = 2` parsed");
    };
    // The second `=` of line 2: the bytes before it are `x = 1\n` (6) and `y = ` (4).
    assert_eq!(offset, 10);
    assert!(!message.is_empty());
}
