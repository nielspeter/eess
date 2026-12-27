//! The escapes of a string that CPython refuses, checked after a parse (plan 0686, task 6): a
//! `\N{…}` naming no character of the version's own Unicode, which Ruff's parser takes where a
//! newer Unicode names it, and every escape Ruff refuses too, so that one place words them all. Each
//! gives CPython's message at CPython's place, as its recorded cases pin
//! (`conformance/cases/py-parse/escapes`).
//!
//! CPython decodes a string's text from a buffer of its own, in ASCII, and its messages count in
//! that buffer; the text of an f-string is decoded a piece at a time.

use std::collections::{BTreeMap, BTreeSet};

use ruff_python_ast::token::{Token, TokenKind, Tokens};
use ruff_python_ast::{AnyStringFlags, StringFlags};
use ruff_python_parser::{LexicalErrorType, ParseError, ParseErrorType};
use ruff_text_size::{Ranged, TextRange, TextSize};

use crate::PyVersion;
use crate::characters;
use crate::checks::Refused;

/// Whether `error` is Ruff's of an escape: what [`first_refused`] words as CPython does.
pub(crate) fn is_escape(error: &ParseError) -> bool {
    matches!(
        &error.error,
        ParseErrorType::Lexical(
            LexicalErrorType::UnicodeError
                | LexicalErrorType::MissingUnicodeLbrace
                | LexicalErrorType::MissingUnicodeRbrace
        )
    )
}

/// The first string of `source` with an escape `version` refuses, by where CPython reports it: of the
/// strings with an escape only the version decides, and of those an error of `errors` is in. The
/// escapes are looked for in the text and their tokens found from there, as most sources have none.
pub(crate) fn first_refused(
    source: &str,
    tokens: &Tokens,
    errors: &[ParseError],
    version: PyVersion,
) -> Option<Refused> {
    // Which names there are is the version's, and 3.12 reads a raw string's format spec as if it
    // were not raw, where every escape can be wrong and Ruff says nothing.
    let letters: &[u8] = if version == PyVersion::Py312 {
        b"NxuU"
    } else {
        b"N"
    };
    let asked = memchr::memchr_iter(b'\\', source.as_bytes()).filter(|at| {
        let letter = source.as_bytes().get(at + 1);
        letter.is_some_and(|letter| letters.contains(letter))
    });
    // Ruff reports an escape past its backslash, at the end of the string where it runs out of it.
    let wrong = errors
        .iter()
        .filter(|error| is_escape(error))
        .filter_map(|error| error.location.start().to_usize().checked_sub(1));
    let strings: BTreeSet<usize> = asked
        .chain(wrong)
        .filter_map(|at| TextSize::try_from(at).ok())
        .map(|at| tokens.partition_point(|token| token.end() <= at))
        .collect();
    let bad: BTreeMap<usize, Bad> = strings
        .into_iter()
        .filter_map(|index| Some((index, bad_in(source, *tokens.get(index)?, version)?)))
        .collect();
    if bad.is_empty() {
        return None;
    }
    placed(tokens, &bad)
}

/// An escape CPython refuses.
struct Bad {
    /// The kind of error its decoder raises, as the parser names it.
    kind: &'static str,
    /// What is wrong, in the decoder's words.
    why: String,
}

impl Bad {
    fn unicode(why: String) -> Bad {
        Bad {
            kind: "unicode error",
            why,
        }
    }

    /// The syntax error the parser makes of it, at `offset`.
    fn refused(&self, offset: TextSize) -> Refused {
        Refused {
            message: format!("({}) {}", self.kind, self.why).into(),
            offset,
        }
    }
}

/// The first escape `version` refuses in the string `token`.
fn bad_in(source: &str, token: Token, version: PyVersion) -> Option<Bad> {
    let flags = token.string_flags()?;
    let raw = is_raw(token);
    match token.kind() {
        TokenKind::String if !raw => {
            let body = TextRange::new(
                token.start() + flags.opener_len(),
                token.end().checked_sub(flags.closer_len())?,
            );
            let buffer = buffer(source.get(body.to_std_range())?);
            if flags.is_byte_string() {
                bad_byte_escape(&buffer).map(|why| Bad {
                    kind: "value error",
                    why,
                })
            } else {
                bad_escape(&buffer, version).map(Bad::unicode)
            }
        }
        TokenKind::FStringMiddle | TokenKind::TStringMiddle
            if !raw || version == PyVersion::Py312 =>
        {
            pieces(source.get(token.range().to_std_range())?)
                .into_iter()
                .find_map(|piece| bad_escape(&buffer(piece), version))
                .map(Bad::unicode)
        }
        _ => None,
    }
}

/// What the tokens before a point have opened.
enum Open<'b> {
    /// An f-string or a t-string, and what is first wrong in its own text.
    String(Option<&'b Bad>),
    /// A brace, of a replacement field or in one.
    Brace,
}

/// The first of `bad`, what is wrong in the tokens at their places in `tokens`, by where CPython
/// reports it: a string at its start; the own text of an f-string, which CPython decodes once it has
/// read the string, at its closing quotes; a format spec's as it reads the spec, where the decoder's
/// error leaves the parser as it is, with no place.
fn placed(tokens: &Tokens, bad: &BTreeMap<usize, Bad>) -> Option<Refused> {
    let mut open: Vec<Open> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let bad = bad.get(&index);
        match token.kind() {
            TokenKind::FStringStart | TokenKind::TStringStart => open.push(Open::String(None)),
            TokenKind::Lbrace => open.push(Open::Brace),
            TokenKind::Rbrace => {
                open.pop_if(|open| matches!(open, Open::Brace));
            }
            TokenKind::FStringMiddle | TokenKind::TStringMiddle => match (open.last_mut(), bad) {
                // A raw string's own text is never decoded.
                (Some(Open::String(first)), Some(bad)) if !is_raw(*token) => {
                    first.get_or_insert(bad);
                }
                (Some(Open::Brace), Some(bad)) => {
                    return Some(Refused {
                        message: bad.why.clone().into(),
                        offset: token.start(),
                    });
                }
                _ => {}
            },
            TokenKind::FStringEnd | TokenKind::TStringEnd => {
                while let Some(closed) = open.pop() {
                    match closed {
                        Open::Brace => {}
                        Open::String(None) => break,
                        Open::String(Some(bad)) => return Some(bad.refused(token.start())),
                    }
                }
            }
            _ => {
                if let Some(bad) = bad {
                    return Some(bad.refused(token.start()));
                }
            }
        }
    }
    None
}

fn is_raw(token: Token) -> bool {
    token
        .string_flags()
        .is_some_and(AnyStringFlags::is_raw_string)
}

/// The pieces CPython's tokenizer cuts the text of an f-string into: after the first of a doubled
/// brace, whose second is dropped, and after each `\N{…}`.
fn pieces(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut from = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            // A brace after a backslash is a brace all the same.
            '\\' if !matches!(chars.peek(), Some((_, '{' | '}'))) => {
                let named = chars.next().is_some_and(|(_, c)| c == 'N')
                    && chars.next_if(|(_, c)| *c == '{').is_some();
                if named && let Some((close, _)) = chars.by_ref().find(|(_, c)| *c == '}') {
                    found.extend(text.get(from..=close));
                    from = close + 1;
                }
            }
            '{' | '}' => {
                if let Some((second, _)) = chars.next_if(|(_, next)| *next == c) {
                    found.extend(text.get(from..=at));
                    from = second + 1;
                }
            }
            _ => {}
        }
    }
    found.extend(text.get(from..));
    found
}

/// The buffer CPython decodes `text` from (`decode_unicode_with_escapes`): each line break one
/// `\n`, each character outside ASCII its `\UXXXXXXXX`, and a backslash before one, or at the end,
/// written `\u005c`.
fn buffer(text: &str) -> String {
    let mut buffer = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                buffer.push('\\');
                match chars.next_if(|next| next.is_ascii() && *next != '\r') {
                    Some(escaped) => buffer.push(escaped),
                    None if chars.peek() == Some(&'\r') => {}
                    None => buffer.push_str("u005c"),
                }
            }
            '\r' => {
                chars.next_if_eq(&'\n');
                buffer.push('\n');
            }
            c if c.is_ascii() => buffer.push(c),
            c => {
                buffer.push_str(r"\U");
                buffer.push_str(&format!("{:08x}", u32::from(c)));
            }
        }
    }
    buffer
}

/// The first escape in the decoder's `buffer` that `version` refuses, as the decoder says it.
fn bad_escape(buffer: &str, version: PyVersion) -> Option<String> {
    let mut at = 0;
    loop {
        let start = at + buffer.get(at..)?.find('\\')?;
        let escaped = buffer.as_bytes().get(start + 1)?;
        let read = match escaped {
            b'x' => hex(buffer, start + 2, 2).map_err(|end| (end, r"truncated \xXX escape")),
            b'u' => hex(buffer, start + 2, 4).map_err(|end| (end, r"truncated \uXXXX escape")),
            b'U' => hex(buffer, start + 2, 8)
                .map_err(|end| (end, r"truncated \UXXXXXXXX escape"))
                .and_then(|(end, code)| {
                    if code > u32::from(char::MAX) {
                        return Err((end, "illegal Unicode character"));
                    }
                    Ok((end, code))
                }),
            b'N' => named(buffer, start + 2, version),
            _ => Ok((start + 2, 0)),
        };
        match read {
            Ok((end, _)) => at = end,
            Err((end, why)) => {
                return Some(format!(
                    "'unicodeescape' codec can't decode bytes in position {start}-{}: {why}",
                    end.saturating_sub(1)
                ));
            }
        }
    }
}

/// The `digits` hexadecimal digits at `from`: where they end and their number, or where the first
/// that is not one is.
fn hex(buffer: &str, from: usize, digits: usize) -> Result<(usize, u32), usize> {
    let mut number = 0;
    for at in from..from + digits {
        let digit = buffer
            .as_bytes()
            .get(at)
            .and_then(|byte| char::from(*byte).to_digit(16))
            .ok_or(at)?;
        number = number << 4 | digit;
    }
    Ok((from + digits, number))
}

/// The `{name}` at `from`: where it ends, or where the decoder stops and why.
fn named(
    buffer: &str,
    from: usize,
    version: PyVersion,
) -> Result<(usize, u32), (usize, &'static str)> {
    const MALFORMED: &str = r"malformed \N character escape";
    let rest = buffer.get(from..).unwrap_or_default();
    let Some(name) = rest.strip_prefix('{') else {
        return Err((from, MALFORMED));
    };
    match name.find('}') {
        None => Err((buffer.len(), MALFORMED)),
        Some(0) => Err((from + 1, MALFORMED)),
        Some(length) => {
            let end = from + 1 + length + 1;
            match name.get(..length) {
                Some(name) if characters::reads(name, version) => Ok((end, 0)),
                _ => Err((end, "unknown Unicode character name")),
            }
        }
    }
}

/// The first escape in a `bytes` literal's `buffer` that CPython refuses, as it says it: only an
/// `\x` can be wrong there.
fn bad_byte_escape(buffer: &str) -> Option<String> {
    let mut at = 0;
    loop {
        let start = at + buffer.get(at..)?.find('\\')?;
        at = match buffer.as_bytes().get(start + 1)? {
            b'x' => match hex(buffer, start + 2, 2) {
                Ok((end, _)) => end,
                Err(_) => {
                    return Some(format!(r"invalid \x escape at position {start}"));
                }
            },
            _ => start + 2,
        };
    }
}
