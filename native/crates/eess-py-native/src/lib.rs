//! eess-py-native: the engine of eess-py, the Python dialect of eess (plan 0686, ADR-025 and
//! ADR-026). It reads Python with Ruff's parser, Ruff 0.17.6's crates vendored under `vendor/ruff`
//! (their patches are listed in this crate's `Cargo.toml`).
//!
//! It reads a source's bytes as CPython decodes them (`text`) and parses it as a module, with
//! CPython's tokenizer limits (`tokenizer`), declines a source nested too deeply to judge (patch 3),
//! and refuses the forms its version does not have (`grammar`), those Ruff's parser accepts and no
//! CPython does (`checks`) and the escapes CPython refuses, by the Unicode of its version
//! (`escapes`); and, the source parsed, what CPython's compiler refuses (`scopes`).
//!
//! The crate reaches the disk only through a read's door ([`disk::Reading`], plan 0795): it denies
//! `std::fs` and `Path`'s disk calls, and the kernel's ways round a read (`native/clippy.toml`).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod arguments;
mod author;
mod bindings;
mod body;
mod characters;
mod checks;
mod classes;
mod comments;
pub mod compiled;
mod cycles;
mod defined;
pub mod disk;
pub mod elements;
mod escapes;
pub mod facts;
mod globs;
mod grammar;
mod handlers;
mod heritage;
mod hints;
mod imports;
pub mod judge;
mod missing;
mod modules;
mod names;
pub mod own_path;
pub mod plan;
pub mod project;
pub mod request;
pub mod resolve;
pub mod scopes;
mod settle;
mod tables;
pub mod targets;
mod text;
mod tokenizer;
pub mod unread;
mod variables;
pub mod waivers;
pub mod words;

pub use modules::readings_worked_out;
pub use text::text;

use crate::checks::Refused;
use ruff_python_ast::{ModModule, PySourceType, PythonVersion};
use ruff_python_parser::{LexicalErrorType, ParseErrorType, Parsed, parse_unchecked_source_as};
use ruff_text_size::TextSize;

/// The CPython a source is read as: the versions eess-py claims (plan 0686). The version chooses the
/// grammar, the character names a string reads, the names of a coding cookie's codecs, and the words
/// of a message that changed between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PyVersion {
    Py312,
    Py313,
    Py314,
    Py315,
}

impl PyVersion {
    /// The version as Ruff names it, whose grammar its parser reads.
    fn grammar(self) -> PythonVersion {
        match self {
            PyVersion::Py312 => PythonVersion::PY312,
            PyVersion::Py313 => PythonVersion::PY313,
            PyVersion::Py314 => PythonVersion::PY314,
            PyVersion::Py315 => PythonVersion::PY315,
        }
    }

    pub const ALL: [PyVersion; 4] = [
        PyVersion::Py312,
        PyVersion::Py313,
        PyVersion::Py314,
        PyVersion::Py315,
    ];

    /// `major.minor`, as `platform.python_version()` begins.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            PyVersion::Py312 => "3.12",
            PyVersion::Py313 => "3.13",
            PyVersion::Py314 => "3.14",
            PyVersion::Py315 => "3.15",
        }
    }
}

/// Why eess-py does not judge a source: a closed list, each by its name and with its remedy. A
/// declined file is a cause of every rule whose verdict it could change, never a pass (ADR-026
/// clause 5, and clause 6 as proposed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declined {
    /// The source nests deeper than the parser's guard (`MAX_RECURSION_DEPTH`, 100 levels; patch
    /// 3), or a chain of operators, calls, attributes or subscripts builds a tree that deep (patch
    /// 4): the parser stopped there rather than run out of stack. CPython parses some such sources
    /// and refuses others as "too complex to parse", by a count of its own that no depth matches
    /// (spike 0687 and bug 0688), so eess-py judges neither.
    NestedTooDeeply,
    /// The source's coding cookie names this codec, as it is written, and it is neither UTF-8 nor,
    /// over a source in ASCII, ASCII: eess-py decodes no other (decision 3).
    Encoding(String),
    /// The source's bytes are not UTF-8, and no cookie says what they are in.
    NotUtf8,
    /// The source cannot be read from the disk.
    NotRead,
}

impl Declined {
    /// The reason's name.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Declined::NestedTooDeeply => "nested-too-deeply",
            Declined::Encoding(_) => "encoding",
            Declined::NotUtf8 => "not-utf-8",
            Declined::NotRead => "not-read",
        }
    }

    /// Why the file at `file` is not judged, as a sentence that names it.
    #[must_use]
    pub fn why(&self, file: &str) -> String {
        match self {
            Declined::NestedTooDeeply => {
                format!("`{file}` cannot be parsed: it is nested too deeply")
            }
            Declined::Encoding(codec) => format!(
                "`{file}` cannot be read: its `coding` comment declares `{codec}`, and eess reads UTF-8 only"
            ),
            Declined::NotUtf8 => format!("`{file}` cannot be read: its bytes are not UTF-8"),
            Declined::NotRead => format!("`{file}` cannot be read"),
        }
    }

    /// Why the file at `file` is not judged, and what to do about it.
    #[must_use]
    pub fn message(&self, file: &str) -> String {
        format!("{}; {}", self.why(file), self.mend())
    }

    /// What to do about it, but to leave the file out.
    #[must_use]
    pub fn mend(&self) -> &'static str {
        match self {
            Declined::NestedTooDeeply => "simplify the nesting",
            // The comment is what Python reads the bytes by: a file saved as UTF-8 under it is another program.
            Declined::Encoding(_) => "save it as UTF-8 and remove the `coding` comment",
            Declined::NotUtf8 => "save it as UTF-8",
            Declined::NotRead => "make it readable",
        }
    }
}

/// One Python source, read as a module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parse {
    /// The source parsed: a module of this many top-level statements.
    Module { statements: usize },
    /// The source did not parse: its syntax error, the message and the byte offset in the source
    /// where it starts.
    SyntaxError { message: String, offset: u32 },
    /// The source is not judged, for this reason.
    Declined { reason: Declined },
}

/// Parses `source` as a Python module, as `version` reads it.
///
/// The answer, in CPython's order: a tokenizer limit CPython reports (200 open brackets, 100
/// levels of indentation, 150 nested f-strings), which ends the source where it is met, as
/// CPython's tokenizer errors win over its parser's; else the first in the source of the parser's
/// first error, the first form the version does not have (`grammar`), the first Ruff's parser
/// accepts and CPython refuses (`checks`) and the first string with an escape CPython refuses
/// (`escapes`) and the first character of a name that only a newer version reads in one
/// (`characters`), where the guard's stopping the parser is the decline, and the tokenizer's next
/// error is given in the place of any but its own; else what CPython's compiler refuses (`scopes`);
/// else the module. A source on the disk is read with [`text`] first.
#[must_use]
pub fn parse(source: &str, version: PyVersion) -> Parse {
    match module(source, version) {
        Ok(parsed) => Parse::Module {
            statements: parsed.syntax().body.len(),
        },
        Err(answer) => answer,
    }
}

/// The facts of `source` (`facts`), when it parses as a module as `version` reads it; else the
/// answer `parse` gives, a syntax error or a decline, and no facts.
pub fn facts(source: &str, version: PyVersion) -> Result<facts::Facts, Parse> {
    compiled(source, version).map(|(parsed, scopes)| facts::read(source, &parsed, scopes))
}

/// `source` parsed as a module that CPython runs: its tree, or the answer `parse` gives.
fn module(source: &str, version: PyVersion) -> Result<Parsed<ModModule>, Parse> {
    compiled(source, version).map(|(parsed, _)| parsed)
}

/// The own statements of the module `source` is ([`body`]), read from its text alone: of a text whose facts no read holds.
/// `None` where it does not parse as `version` reads it.
fn own_statements(source: &str, version: PyVersion) -> Option<body::Body> {
    let parsed = module(source, version).ok()?;
    let index = ruff_source_file::LineIndex::from_source_text(source);
    Some(body::of(&parsed.syntax().body, &index))
}

/// How many texts this process has parsed ([`compiled`]), whoever asked: the measure of a text that is parsed once, for its
/// facts, however many names are asked of it (bug 0896).
static PARSES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many texts this process has parsed.
#[must_use]
pub fn parses() -> u64 {
    PARSES.load(std::sync::atomic::Ordering::Relaxed)
}

/// A module's tree, and its scopes with what their names are bound to.
type Compiled = (Parsed<ModModule>, (scopes::Scope, scopes::Bindings));

/// `source` parsed as a module, in the order `parse` describes, and what CPython's compiler reads in
/// it; else the answer.
fn compiled(source: &str, version: PyVersion) -> Result<Compiled, Parse> {
    PARSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let parsed = parse_unchecked_source_as(source, PySourceType::Python, version.grammar());
    let errors = parsed.errors();
    if let Some(limit) = errors
        .iter()
        .find_map(|error| tokenizer::limit(error, version))
    {
        return Err(limit.into());
    }
    // The parser's errors, the guard's among them, and the first refused form: the one earliest in
    // the source is the answer, as CPython reports the first error it meets. By place, not by the
    // order the parser met them: it may record an error about a node after the errors inside it
    // (`1 = ` and a line nested past the guard is the target's error, at the `1`). The tree the
    // parser recovered is read only before its earliest error, where it is the source's own.
    let escape = escapes::first_refused(source, parsed.tokens(), errors, version);
    // An error of an escape is the one `escapes` words, where CPython reports it; one it did not
    // find stands as Ruff gives it.
    let first_error = errors
        .iter()
        .filter(|error| escape.is_none() || !escapes::is_escape(error))
        .min_by_key(|error| error.location.start());
    let newer = characters::first_refused(source, parsed.tokens(), version);
    let refused = checks::first_refused(source, parsed.syntax(), parsed.tokens(), version)
        .into_iter()
        .chain(grammar::first_refused(&parsed))
        .chain(escape)
        .min_by_key(|refused| refused.offset)
        .filter(|refused| first_error.is_none_or(|error| refused.offset < error.location.start()));
    let first = refused.as_ref().map(|refused| refused.offset);
    let first = first.or(first_error.map(|error| error.location.start()));
    // After an error of the tokenizer's own CPython reads no further.
    let newer = match newer {
        Some(newer) if first.is_none_or(|first| newer.offset < first) => return Err(newer.into()),
        later => later,
    };
    let refused = match (refused, first_error) {
        (Some(refused), _) => refused,
        (None, Some(error)) => match &error.error {
            ParseErrorType::NestedTooDeeply => {
                return Err(Parse::Declined {
                    reason: Declined::NestedTooDeeply,
                });
            }
            // CPython says so at the last character of the indent, and reads no further, whatever its tokenizer would refuse
            // below.
            ParseErrorType::UnexpectedIndentation => {
                let message = "unexpected indent".into();
                let offset = error.location.end() - TextSize::new(1);
                return Err(Refused { message, offset }.into());
            }
            error_type => {
                if let Some(own) = tokenizer::own_error(source, parsed.tokens(), error, version) {
                    return Err(own.into());
                }
                let offset = error.location.start();
                let message = match error_type {
                    ParseErrorType::Lexical(LexicalErrorType::UnrecognizedToken { .. }) => {
                        checks::unexpected(parsed.tokens(), offset).into()
                    }
                    _ => error_type.to_string().into(),
                };
                Refused { message, offset }
            }
        },
        (None, None) => {
            let scopes = scopes::read(source, &parsed, version)?;
            return Ok((parsed, scopes));
        }
    };
    let held_back = tokenizer::held_back(source, &parsed, refused.offset, newer, version);
    Err(held_back.unwrap_or(refused).into())
}

impl From<Refused> for Parse {
    fn from(refused: Refused) -> Self {
        Parse::SyntaxError {
            message: refused.message.into_owned(),
            offset: u32::from(refused.offset),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Declined, PyVersion};

    /// Each decline's code, which a request answers, and its words, which a cause says; what to do
    /// about it among them, where a reader can do anything.
    #[test]
    fn each_decline_names_its_reason_and_its_remedy() {
        let declines = [
            Declined::NestedTooDeeply,
            Declined::Encoding("latin-1".to_owned()),
            Declined::NotUtf8,
            Declined::NotRead,
        ];
        assert_eq!(
            declines.map(|declined| (declined.code(), declined.message("a.py"))),
            [
                (
                    "nested-too-deeply",
                    "`a.py` cannot be parsed: it is nested too deeply; simplify the nesting".to_owned()
                ),
                (
                    "encoding",
                    "`a.py` cannot be read: its `coding` comment declares `latin-1`, and eess reads UTF-8 only; save it as UTF-8 and remove the `coding` comment".to_owned()
                ),
                (
                    "not-utf-8",
                    "`a.py` cannot be read: its bytes are not UTF-8; save it as UTF-8".to_owned()
                ),
                (
                    "not-read",
                    "`a.py` cannot be read; make it readable".to_owned()
                ),
            ]
        );
    }

    /// The guard's depth is the one spike 0687 measured the stack at.
    #[test]
    fn the_parsers_guard_is_at_a_hundred_levels() {
        assert_eq!(ruff_python_parser::MAX_RECURSION_DEPTH, 100);
    }

    /// An escape Ruff refuses that `escapes` does not find, as in an f-string that is not closed, is
    /// answered as Ruff gives it, never dropped.
    #[test]
    fn an_escape_in_an_unclosed_f_string_is_still_an_error() {
        assert_eq!(
            super::parse("x = f\"\\x4{", PyVersion::Py314),
            super::Parse::SyntaxError {
                message: "Got unexpected unicode".to_owned(),
                offset: 9
            }
        );
    }

    #[test]
    fn each_claimed_version_is_named_as_python_names_it() {
        assert_eq!(
            PyVersion::ALL.map(PyVersion::name),
            ["3.12", "3.13", "3.14", "3.15"]
        );
    }
}
