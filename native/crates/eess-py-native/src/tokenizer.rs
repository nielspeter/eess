//! What CPython's tokenizer says of a source that its parser refuses. Three limits of it end the
//! source where they are met, and so does an error of its own that comes before the parser's. An
//! error of the parser CPython holds back while it reads the rest of the tokens, and gives the first
//! error it meets there instead: a bracket never closed is most often why the parser stopped
//! (`_PyPegen_tokenize_full_source_to_check_for_errors`, bug 0860).

use ruff_python_ast::token::{Token, TokenKind, Tokens};
use ruff_python_ast::{ModModule, StringFlags};
use ruff_python_parser::{
    InterpolatedStringErrorType, LexicalErrorType, ParseError, ParseErrorType, Parsed,
};
use ruff_source_file::LineRanges;
use ruff_text_size::{Ranged, TextLen, TextRange, TextSize};

use crate::PyVersion;
use crate::characters::in_no_token;
use crate::checks::{Refused, after};

/// `error` in CPython's words when it is one of the tokenizer's limits, as `version` words it.
pub(crate) fn limit(error: &ParseError, version: PyVersion) -> Option<Refused> {
    let ParseErrorType::Lexical(lexical) = &error.error else {
        return None;
    };
    let message = match lexical {
        LexicalErrorType::TooManyNestedParentheses | LexicalErrorType::TooManyIndentationLevels => {
            lexical.to_string()
        }
        // CPython 3.14 added t-strings to the limit's words.
        LexicalErrorType::TooManyNestedInterpolatedStrings => match version {
            PyVersion::Py312 | PyVersion::Py313 => "too many nested f-strings".to_owned(),
            PyVersion::Py314 | PyVersion::Py315 => lexical.to_string(),
        },
        _ => return None,
    };
    Some(Refused {
        message: message.into(),
        offset: error.location.start(),
    })
}

/// What CPython's tokenizer says of `error`, and where, when it is an error of the tokenizer's own;
/// `None` where it says nothing, so that the parser's error stands: at what is in a string, which
/// CPython's parser reads; at a character it hands on (`$`); and at the source's end, where
/// [`held_back`] looks for the bracket still open.
pub(crate) fn own_error(
    source: &str,
    tokens: &Tokens,
    error: &ParseError,
    version: PyVersion,
) -> Option<Refused> {
    let ParseErrorType::Lexical(lexical) = &error.error else {
        return None;
    };
    let range = error.location;
    let (message, offset) = match lexical {
        LexicalErrorType::Eof
        | LexicalErrorType::StringError
        | LexicalErrorType::UnicodeError
        | LexicalErrorType::MissingUnicodeLbrace
        | LexicalErrorType::MissingUnicodeRbrace
        | LexicalErrorType::InvalidByteLiteral => return None,
        LexicalErrorType::UnrecognizedToken { tok } if tok.is_ascii_graphic() => return None,
        LexicalErrorType::UnrecognizedToken { tok } => (in_no_token(*tok, version), range.start()),
        LexicalErrorType::UnclosedStringError => {
            let triple = after(tokens, range.start())
                .first()
                .and_then(|token| token.string_flags())
                .is_some_and(StringFlags::is_triple_quoted);
            (unterminated(source, "string", triple, range), range.start())
        }
        LexicalErrorType::FStringError(error) => {
            in_a_string(source, tokens, error, "f-string", range)?
        }
        LexicalErrorType::TStringError(error) => {
            in_a_string(source, tokens, error, "t-string", range)?
        }
        // Of an indentation that a backslash goes on with a line below, the last line.
        LexicalErrorType::IndentationError => (lexical.to_string(), source.line_end(range.end())),
        LexicalErrorType::TabError => (lexical.to_string(), source.line_start(range.end())),
        // Of a number, at the last character of it that CPython's tokenizer read (patch 8).
        LexicalErrorType::OtherError(words) => (words.to_string(), range.end() - TextSize::new(1)),
        // In Ruff's words (bug 0860).
        _ => (lexical.to_string(), range.start()),
    };
    Some(Refused {
        message: message.into(),
        offset,
    })
}

/// CPython's words for a string of `kind` that ends at `range`'s end without its quotes. The line it
/// was detected at is the last that holds any of it.
fn unterminated(source: &str, kind: &str, triple: bool, range: TextRange) -> String {
    let read = &source[TextRange::up_to(range.end())];
    let read = read.strip_suffix(['\n', '\r']).unwrap_or(read);
    let quotes = if triple { "triple-quoted " } else { "" };
    let line = read.count_lines(TextRange::up_to(read.text_len())) + 1;
    format!("unterminated {quotes}{kind} literal (detected at line {line})")
}

/// What CPython's tokenizer says of `error` at `range` in a string with fields, of `kind`: an
/// unterminated one at its start, a line break in a format spec at the break. A string that the
/// source ends in a field of is `None`: the field's bracket is what is not closed.
fn in_a_string(
    source: &str,
    tokens: &Tokens,
    error: &InterpolatedStringErrorType,
    kind: &str,
    range: TextRange,
) -> Option<(String, TextSize)> {
    let triple = *error == InterpolatedStringErrorType::UnterminatedTripleQuotedString;
    // After a field in the spec the tokenizer no longer knows that it is in one.
    let after_a_field = source[TextRange::up_to(range.start())].ends_with('}');
    match error {
        InterpolatedStringErrorType::NewlineInFormatSpec if !after_a_field => Some((
            format!(
                "{kind}: newlines are not allowed in format specifiers for single quoted {kind}s"
            ),
            range.end(),
        )),
        InterpolatedStringErrorType::NewlineInFormatSpec
        | InterpolatedStringErrorType::UnterminatedString
        | InterpolatedStringErrorType::UnterminatedTripleQuotedString => {
            let mut open: Vec<&Token> = Vec::new();
            for token in tokens
                .iter()
                .take_while(|token| token.start() < range.start())
            {
                match token.kind() {
                    kind if opens(kind) || starts_a_string(kind) => open.push(token),
                    TokenKind::FStringEnd | TokenKind::TStringEnd => drop(open.pop()),
                    kind if closes(kind).is_some() => drop(open.pop()),
                    _ => {}
                }
            }
            let in_a_field = open.last().is_some_and(|last| opens(last.kind()));
            if in_a_field && !triple && range.end() == source.text_len() {
                return None;
            }
            let start = open
                .iter()
                .rfind(|token| starts_a_string(token.kind()))
                .map_or(range.start(), |token| token.start());
            Some((unterminated(source, kind, triple, range), start))
        }
        // In Ruff's words (bug 0860).
        _ => Some((format!("{kind}: {error}"), range.start())),
    }
}

fn starts_a_string(kind: TokenKind) -> bool {
    matches!(kind, TokenKind::FStringStart | TokenKind::TStringStart)
}

fn opens(kind: TokenKind) -> bool {
    matches!(kind, TokenKind::Lpar | TokenKind::Lsqb | TokenKind::Lbrace)
}

/// The kind of bracket that one of `kind` closes; `None` for what closes none.
fn closes(kind: TokenKind) -> Option<TokenKind> {
    match kind {
        TokenKind::Rpar => Some(TokenKind::Lpar),
        TokenKind::Rsqb => Some(TokenKind::Lsqb),
        TokenKind::Rbrace => Some(TokenKind::Lbrace),
        _ => None,
    }
}

/// The tokenizer's error that CPython reports in the place of the parser's error at `at`: the first
/// it has from there on, `newer` among them, the first character that `version` reads in no name. A
/// closing bracket that closes none or another; a string not terminated, a
/// character no token holds or a malformed number (at its other errors it stops and says nothing);
/// or, at the source's end, the last bracket still open, where the parser's error is on a line below
/// it.
pub(crate) fn held_back(
    source: &str,
    parsed: &Parsed<ModModule>,
    at: TextSize,
    newer: Option<Refused>,
    version: PyVersion,
) -> Option<Refused> {
    let tokens = parsed.tokens();
    let mut read = tokens.iter().peekable();
    let mut open: Vec<&Token> = Vec::new();
    let newer = newer.map(|newer| (newer.offset, Held::Said(newer)));
    let mut errors: Vec<(TextSize, Held)> = parsed
        .errors()
        .iter()
        .filter(|error| error.location.start() >= at)
        .filter_map(|error| {
            let own = own_error(source, tokens, error, version)?;
            Some((error.location.start(), Held::of(error, own)))
        })
        .chain(newer)
        .collect();
    errors.sort_by_key(|(start, _)| *start);
    for error in errors.into_iter().map(Some).chain([None]) {
        let end = error
            .as_ref()
            .map_or(source.text_len(), |(start, _)| *start);
        while let Some(token) = read.next_if(|token| token.start() < end) {
            if opens(token.kind()) {
                open.push(token);
            } else if let Some(kind) = closes(token.kind()) {
                let opened = open.pop();
                if opened.is_none_or(|bracket| bracket.kind() != kind) {
                    return Some(Refused {
                        message: closes_another(source, token, opened).into(),
                        offset: token.start(),
                    });
                }
            }
        }
        match error {
            // Of a line in a bracket, which CPython's tokenizer does not leave where a statement seems
            // to start in it, as Ruff's does.
            Some((_, Held::Indentation)) if !open.is_empty() => {}
            Some((_, Held::Said(refused))) => return Some(refused),
            Some((_, Held::Indentation | Held::Unsaid)) => return None,
            None => break,
        }
    }
    let bracket = open.pop()?;
    // Where Ruff's tokenizer leaves the bracket it ends the line, which CPython's does not: the token
    // the parser stopped at is the next one.
    let below = after(tokens, at)
        .iter()
        .find(|token| !ends_a_line(token.kind()))
        .is_none_or(|token| source.line_start(token.start()) > bracket.start());
    below.then(|| Refused {
        message: format!("'{}' was never closed", &source[bracket.range()]).into(),
        offset: bracket.start(),
    })
}

/// An error of the tokenizer's own below the parser's: one that CPython gives in its place, or one it
/// stops at and says nothing of, an indentation's told from the others.
enum Held {
    Said(Refused),
    Indentation,
    Unsaid,
}

impl Held {
    /// `own`, as CPython words `error`, where it gives it.
    fn of(error: &ParseError, own: Refused) -> Held {
        match &error.error {
            ParseErrorType::Lexical(
                LexicalErrorType::IndentationError | LexicalErrorType::TabError,
            ) => Held::Indentation,
            ParseErrorType::Lexical(
                LexicalErrorType::UnclosedStringError
                | LexicalErrorType::UnrecognizedToken { .. }
                | LexicalErrorType::OtherError(_),
            ) => Held::Said(own),
            _ => Held::Unsaid,
        }
    }
}

/// CPython's words for `closing`, a bracket that closes none, or closes `opened`, one of another
/// kind.
fn closes_another(source: &str, closing: &Token, opened: Option<&Token>) -> String {
    let written = &source[closing.range()];
    let Some(opened) = opened else {
        return format!("unmatched '{written}'");
    };
    let line = |token: &Token| source.count_lines(TextRange::up_to(token.start())) + 1;
    let mut message = format!(
        "closing parenthesis '{written}' does not match opening parenthesis '{}'",
        &source[opened.range()]
    );
    if line(opened) != line(closing) {
        message.push_str(&format!(" on line {}", line(opened)));
    }
    message
}

/// Whether a token of `kind` is one of a line's end, or a comment.
fn ends_a_line(kind: TokenKind) -> bool {
    kind.is_trivia()
        || matches!(
            kind,
            TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent | TokenKind::EndOfFile
        )
}
