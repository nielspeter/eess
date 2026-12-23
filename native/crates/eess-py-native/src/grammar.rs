//! The forms a version of Python does not have, which Ruff's parser reads and names against the
//! version it is given (`Parsed::unsupported_syntax_errors`): each in CPython's words, at CPython's
//! place (plan 0686, task 7). To a CPython without the form it is no form at all, so the error is
//! the one its grammar comes to: at the string after the name `t`, at the `import` after `lazy`.
//!
//! The default of a type parameter is worded by the statement it is in, which Ruff's error does not
//! say: `checks` words it, for the kinds of parameter Ruff leaves out too.

use std::borrow::Cow;

use ruff_python_ast::token::{Token, TokenKind, Tokens};
use ruff_python_ast::{ModModule, StringFlags};
use ruff_python_parser::{Parsed, UnsupportedSyntaxError, UnsupportedSyntaxErrorKind};
use ruff_text_size::{Ranged, TextRange, TextSize};

use crate::checks::{INVALID_SYNTAX, Refused, after, unexpected};

/// The first form in `parsed` that the version it was parsed for does not have, by where CPython
/// reports it.
pub(crate) fn first_refused(parsed: &Parsed<ModModule>) -> Option<Refused> {
    parsed
        .unsupported_syntax_errors()
        .iter()
        .map(|error| refused(parsed.tokens(), error))
        .min_by_key(|refused| refused.offset)
}

/// `error` as CPython says it. A kind with no words of its own is "invalid syntax" where the form
/// starts, as a sign before a number in a pattern is: no kind is let pass.
fn refused(tokens: &Tokens, error: &UnsupportedSyntaxError) -> Refused {
    let start = error.range.start();
    let (message, offset) = match error.kind {
        UnsupportedSyntaxErrorKind::LazyImportStatement => {
            (INVALID_SYNTAX, past(tokens, start, TokenKind::Lazy))
        }
        UnsupportedSyntaxErrorKind::TemplateStrings => {
            (unexpected(tokens, start), its_quote(tokens, start))
        }
        UnsupportedSyntaxErrorKind::UnpackingInComprehension(_) => {
            let stars = after(tokens, start).first().map(Token::kind);
            let of_a_dict = stars == Some(TokenKind::DoubleStar);
            let message = if of_a_dict {
                DICT_IN_COMPREHENSION
            } else {
                ITERABLE_IN_COMPREHENSION
            };
            (message, start)
        }
        UnsupportedSyntaxErrorKind::UnparenthesizedExceptionTypes => {
            match one_and_a_comma(tokens, error.range) {
                Some(comma) => (INVALID_SYNTAX, comma),
                None => (EXCEPTION_TYPES, start),
            }
        }
        UnsupportedSyntaxErrorKind::ParenthesizedKeywordArgumentName => {
            (KEYWORD_IN_PARENTHESES, past(tokens, start, TokenKind::Lpar))
        }
        _ => (INVALID_SYNTAX, start),
    };
    Refused {
        message: Cow::Borrowed(message),
        offset,
    }
}

const ITERABLE_IN_COMPREHENSION: &str = "iterable unpacking cannot be used in comprehension";
const DICT_IN_COMPREHENSION: &str = "dict unpacking cannot be used in dict comprehension";
const EXCEPTION_TYPES: &str = "multiple exception types must be parenthesized";
const KEYWORD_IN_PARENTHESES: &str =
    "expression cannot contain assignment, perhaps you meant \"==\"?";

/// The first token from `start` on that is none of `kind`: the `import` after `lazy`, the name
/// after its brackets.
fn past(tokens: &Tokens, start: TextSize, kind: TokenKind) -> TextSize {
    after(tokens, start)
        .iter()
        .find(|token| !token.kind().is_trivia() && token.kind() != kind)
        .map_or(start, Ranged::start)
}

/// The comma of a tuple at `range` that holds one type and a comma after it (`except A, :`): CPython
/// has words for two types or more, and stops at this one's comma.
fn one_and_a_comma(tokens: &Tokens, range: TextRange) -> Option<TextSize> {
    let mut nested = 0_i32;
    let mut comma = None;
    for token in after(tokens, range.start())
        .iter()
        .take_while(|token| token.start() < range.end())
        .filter(|token| !token.kind().is_trivia())
    {
        if comma.is_some() {
            return None;
        }
        match token.kind() {
            TokenKind::Lpar | TokenKind::Lsqb | TokenKind::Lbrace => nested += 1,
            TokenKind::Rpar | TokenKind::Rsqb | TokenKind::Rbrace => nested -= 1,
            TokenKind::Comma if nested == 0 => comma = Some(token.start()),
            _ => {}
        }
    }
    comma
}

/// The quote of the t-string that starts at `start`: to a CPython without t-strings the letters
/// before it are a name, and the string after a name is the error.
fn its_quote(tokens: &Tokens, start: TextSize) -> TextSize {
    let prefix = after(tokens, start)
        .first()
        .and_then(|token| token.string_flags())
        .map(|flags| TextSize::of(flags.prefix().as_str()));
    start + prefix.unwrap_or_default()
}
