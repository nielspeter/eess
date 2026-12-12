//! eess-py-native: the engine of eess-py, the Python dialect of eess (plan 0686, ADR-025 and
//! ADR-026). It reads Python with Ruff's parser, Ruff 0.17.6's crates vendored under `vendor/ruff`
//! (their patches are listed in this crate's `Cargo.toml`).
//!
//! So far it parses one source as a module. Which grammar, which syntax errors CPython also
//! reports, and which encodings are read come in the tasks after (plan 0686, phase A).

use ruff_python_parser::parse_module;

/// One Python source, read as a module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parse {
    /// The source parsed: a module of this many top-level statements.
    Module { statements: usize },
    /// The source did not parse: the parser's first syntax error, its message and the byte offset
    /// in the source where it starts.
    SyntaxError { message: String, offset: u32 },
}

/// Parses `source` as a Python module.
#[must_use]
pub fn parse(source: &str) -> Parse {
    match parse_module(source) {
        Ok(parsed) => Parse::Module {
            statements: parsed.suite().len(),
        },
        Err(error) => Parse::SyntaxError {
            message: error.error.to_string(),
            offset: u32::from(error.location.start()),
        },
    }
}
