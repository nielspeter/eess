//! What a call is given (plan 1069): each argument in the order written, how it is given, and its text as the source writes it.
//!
//! The facts hold where an argument's text is, not the text ([`ArgumentAt`]): a project's calls are many, and the texts of what they are
//! given added 6.4% to the peak of the largest project's read, where their places add 1.8%. It is cut from the source, which a
//! project's file keeps beside its facts, where someone asks ([`Call::arguments`]).
use ruff_python_ast::name::Name;
use ruff_python_ast::{ArgOrKeyword, Expr, ExprCall};
use ruff_text_size::{Ranged, TextRange};
use serde::Serialize;
use serde_json::Value;

use crate::facts::{Call, Facts};

/// An argument of a call, by where its value is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgumentAt {
    how: How,
    value: TextRange,
}

/// How a call gives an argument, with the name that a keyword gives it by, as Python reads that name (`ﬁn` is `fin`).
#[derive(Debug, Clone, PartialEq, Eq)]
enum How {
    Positional,
    Keyword(Name),
    /// `*rest`.
    VarPositional,
    /// `**more`.
    VarKeyword,
}

/// An argument as its file writes it: what the oracle records of one (`eess-py-facts/1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Argument<'f> {
    /// The keyword it is given by; `None` by its place, and for `*rest` and `**more`.
    pub name: Option<&'f str>,
    /// One of [`KINDS`].
    pub kind: &'static str,
    /// Its expression as written: of `*rest`, `rest`.
    pub value: &'f str,
}

/// The kinds there are, those of a `*` and a `**` by the names a parameter's have (`inspect.Parameter.kind`).
pub(crate) const KINDS: &[&str] = &["positional", "keyword", "var-positional", "var-keyword"];

/// What `call` is given, in the order written.
pub(crate) fn of(call: &ExprCall) -> Box<[ArgumentAt]> {
    let given = call.arguments.iter_source_order();
    given
        .map(|given| match given {
            ArgOrKeyword::Arg(Expr::Starred(rest)) => (How::VarPositional, rest.value.range()),
            // A generator given alone needs no brackets of its own, and Python places it at the call's.
            ArgOrKeyword::Arg(Expr::Generator(alone)) if !alone.parenthesized => {
                (How::Positional, call.arguments.range)
            }
            ArgOrKeyword::Arg(value) => (How::Positional, value.range()),
            ArgOrKeyword::Keyword(keyword) => {
                let name = keyword.arg.as_ref().map(|name| name.id.clone());
                let how = name.map_or(How::VarKeyword, How::Keyword);
                (how, keyword.value.range())
            }
        })
        .map(|(how, value)| ArgumentAt { how, value })
        .collect()
}

impl Call {
    /// What it is given, in the order written, cut from `source`, the text these facts are of: nothing for a decorator that is a
    /// name alone. `None` where a place of theirs is none of `source`'s, which is then another text: never an argument without its value.
    pub fn arguments<'f>(&'f self, source: &'f str) -> Option<Vec<Argument<'f>>> {
        let given = self.given.iter().map(|ArgumentAt { how, value }| {
            let (name, kind) = match how {
                How::Positional => (None, "positional"),
                How::Keyword(name) => (Some(name.as_str()), "keyword"),
                How::VarPositional => (None, "var-positional"),
                How::VarKeyword => (None, "var-keyword"),
            };
            let value = source.get(value.start().to_usize()..value.end().to_usize())?;
            Some(Argument { name, kind, value })
        });
        given.collect()
    }
}

impl Facts {
    /// These facts, of `source`, as the oracle records them: each call with its arguments, which the facts hold by their places.
    pub fn recorded(&self, source: &str) -> serde_json::Result<Value> {
        let mut said = serde_json::to_value(self)?;
        let calls = said.get_mut("calls").and_then(Value::as_array_mut);
        for (said, call) in calls.into_iter().flatten().zip(&self.calls) {
            if let Some(said) = said.as_object_mut() {
                let given = serde_json::to_value(call.arguments(source))?;
                said.insert("arguments".to_owned(), given);
            }
        }
        Ok(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two places of the text and a name that is the parser's own: the largest project of the corpus has 533,967 calls.
    #[test]
    fn an_argument_is_held_in_24_bytes_and_no_text_of_its_own() {
        assert_eq!(size_of::<ArgumentAt>(), 24);
    }

    /// A text shorter than the one the facts are of, and one with a character across a place of theirs.
    #[test]
    fn a_text_the_facts_are_not_of_gives_no_argument_and_no_empty_one() {
        let source = "f(one, key=\"two\")\n";
        let facts = crate::facts(source, crate::PyVersion::Py314).unwrap();
        let call = facts.calls.first().unwrap();
        let given = |text| Some(call.arguments(text)?.iter().map(|a| a.value).collect());
        assert_eq!(given(source), Some(vec!["one", "\"two\""]));
        assert_eq!(given("f(one)"), None);
        assert_eq!(given("fæone, key=\"two\")"), None);
    }
}
