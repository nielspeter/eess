//! The forms Ruff's parser accepts and CPython refuses (lab finding 4127), checked
//! after a parse without errors (plan 0686, task 5). Each gives CPython's message at CPython's
//! position, as its recorded cases pin (`conformance/cases/py-parse/forms`).
//!
//! The statement walk and the pattern walk recurse only where the parser did, through its guard
//! (spike 0687); the third check is a scan of the tokens. None walks expressions, though since bug
//! 0688 the guard bounds the chains the parser builds in a loop too.

use std::borrow::Cow;

use ruff_python_ast::statement_visitor::{StatementVisitor, walk_stmt};
use ruff_python_ast::token::{Token, TokenKind, Tokens};
use ruff_python_ast::{ModModule, Pattern, Stmt, StmtTry};
use ruff_text_size::{Ranged, TextSize};

/// A form CPython refuses: its message and where CPython reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refused {
    pub message: Cow<'static, str>,
    pub offset: TextSize,
}

const INVALID_SYNTAX: &str = "invalid syntax";
const TRY_WITHOUT_EXCEPT: &str = "expected 'except' or 'finally' block";

/// The first of the forms in `module`, parsed from `source`, by where CPython reports it.
pub(crate) fn first_refused(source: &str, module: &ModModule, tokens: &Tokens) -> Option<Refused> {
    let mut checks = Checks {
        tokens,
        first: yield_before_a_comma(source, tokens),
    };
    checks.visit_body(&module.body);
    checks.first
}

/// A bare `yield` followed by a comma (`yield, x`; `x = yield, 1`; `(yield, 1)`): a `yield` is an
/// element of no tuple unless it is parenthesized, and a `yield` with a value takes the comma into
/// its value, so the comma after a bare one is the error, where CPython reports it. The word is
/// looked for in the text and its token found from there: most sources have no `yield`, and a scan
/// of every token cost 3% of the parse time, `str::match_indices` 8% (measured).
fn yield_before_a_comma(source: &str, tokens: &Tokens) -> Option<Refused> {
    memchr::memmem::find_iter(source.as_bytes(), b"yield").find_map(|at| {
        let at = TextSize::try_from(at).ok()?;
        let token = tokens.get(tokens.partition_point(|token| token.start() < at))?;
        if token.start() != at || token.kind() != TokenKind::Yield {
            return None;
        }
        let comma = next(tokens, token.end())?;
        (comma.kind() == TokenKind::Comma).then(|| Refused {
            message: match field_around(tokens, token.start()) {
                Some(Interpolated::F) => F_STRING_FIELD,
                Some(Interpolated::T) => T_STRING_FIELD,
                None => INVALID_SYNTAX,
            }
            .into(),
            offset: comma.start(),
        })
    })
}

/// In an f-string's replacement field CPython words the error after a bare `yield` as the field's
/// (`f'{yield, 1}'`), at the same comma; in a t-string's, Python 3.14's t-string words.
const F_STRING_FIELD: &str = "f-string: expecting '=', or '!', or ':', or '}'";
const T_STRING_FIELD: &str = "t-string: expecting '=', or '!', or ':', or '}'";

/// The kind of string a replacement field belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Interpolated {
    F,
    T,
}

/// What the tokens before a point have opened.
#[derive(Clone, Copy)]
enum Open {
    /// An f-string or a t-string.
    String(Interpolated),
    /// A replacement field of one, and whether its format spec (after a `:`) has begun.
    Field(Interpolated, bool),
    /// A bracket, of an expression or of a field's expression.
    Bracket,
}

/// The kind of string whose replacement field holds `offset` directly, not in a bracket the
/// field's expression opened; `None` outside a field, or inside such a bracket. There, CPython
/// words the error after the longest expression the field could still begin (`f'{g(yield, 1)}'`
/// at the `(`), which no scan of tokens decides (bug 0689). Read only where a form is refused, so
/// a source without one costs nothing.
fn field_around(tokens: &Tokens, offset: TextSize) -> Option<Interpolated> {
    let mut open: Vec<Open> = Vec::new();
    for token in tokens.iter().take_while(|token| token.start() < offset) {
        match token.kind() {
            TokenKind::FStringStart => open.push(Open::String(Interpolated::F)),
            TokenKind::TStringStart => open.push(Open::String(Interpolated::T)),
            // Balanced before the parser's first error, the only place an answer is taken from.
            TokenKind::FStringEnd | TokenKind::TStringEnd => open.truncate(
                open.iter()
                    .rposition(|open| matches!(open, Open::String(_)))
                    .unwrap_or_default(),
            ),
            TokenKind::Lbrace => open.push(match open.last() {
                Some(Open::String(kind) | Open::Field(kind, true)) => Open::Field(*kind, false),
                _ => Open::Bracket,
            }),
            TokenKind::Lpar | TokenKind::Lsqb => open.push(Open::Bracket),
            TokenKind::Rpar | TokenKind::Rsqb | TokenKind::Rbrace => {
                open.pop_if(|open| !matches!(open, Open::String(_)));
            }
            TokenKind::Colon => {
                if let Some(Open::Field(_, spec)) = open.last_mut() {
                    *spec = true;
                }
            }
            _ => {}
        }
    }
    match open.last() {
        Some(Open::Field(kind, false)) => Some(*kind),
        _ => None,
    }
}

struct Checks<'t> {
    tokens: &'t Tokens,
    first: Option<Refused>,
}

impl Checks<'_> {
    /// Keeps the earlier of the form found first and `refused`.
    fn found(&mut self, refused: Option<Refused>) {
        self.first = self
            .first
            .take()
            .into_iter()
            .chain(refused)
            .min_by_key(|refused| refused.offset);
    }

    /// A `try` with an `else` and no `except` (`try: … else: … finally: …`): CPython asks for an
    /// `except` at the `else`.
    fn try_else_without_except(&mut self, stmt: &StmtTry) {
        let (Some(last), Some(first_else)) = (stmt.body.last(), stmt.orelse.first()) else {
            return;
        };
        if !stmt.handlers.is_empty() {
            return;
        }
        let keyword = after(self.tokens, last.end())
            .iter()
            .take_while(|token| token.start() < first_else.start())
            .find(|token| token.kind() == TokenKind::Else);
        self.found(keyword.map(|keyword| Refused {
            message: TRY_WITHOUT_EXCEPT.into(),
            offset: keyword.start(),
        }));
    }

    /// A star pattern alone in parentheses (`case [(*rest), x]`): CPython's pattern in parentheses
    /// is never a star, and it reports the closing parenthesis.
    fn pattern(&mut self, pattern: &Pattern) {
        match pattern {
            Pattern::MatchStar(star) => {
                let open = previous(self.tokens, star.start()).map(Token::kind);
                let close = next(self.tokens, star.end()).filter(|close| {
                    open == Some(TokenKind::Lpar) && close.kind() == TokenKind::Rpar
                });
                self.found(close.map(|close| Refused {
                    message: INVALID_SYNTAX.into(),
                    offset: close.start(),
                }));
            }
            Pattern::MatchSequence(sequence) => self.patterns(&sequence.patterns),
            Pattern::MatchMapping(mapping) => self.patterns(&mapping.patterns),
            Pattern::MatchClass(class) => {
                self.patterns(&class.arguments.patterns);
                for keyword in &class.arguments.keywords {
                    self.pattern(&keyword.pattern);
                }
            }
            Pattern::MatchAs(alias) => {
                if let Some(pattern) = &alias.pattern {
                    self.pattern(pattern);
                }
            }
            Pattern::MatchOr(or) => self.patterns(&or.patterns),
            Pattern::MatchValue(_) | Pattern::MatchSingleton(_) => {}
        }
    }

    fn patterns(&mut self, patterns: &[Pattern]) {
        for pattern in patterns {
            self.pattern(pattern);
        }
    }
}

impl<'a> StatementVisitor<'a> for Checks<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Try(stmt) => self.try_else_without_except(stmt),
            Stmt::Match(stmt) => {
                for case in &stmt.cases {
                    self.pattern(&case.pattern);
                }
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }
}

/// The tokens from `offset` on (`offset` is a node's end, so a token boundary).
fn after(tokens: &Tokens, offset: TextSize) -> &[Token] {
    let from = tokens.partition_point(|token| token.end() <= offset);
    tokens.get(from..).unwrap_or_default()
}

/// The last token before `offset` that is not a comment or a line break inside brackets.
fn previous(tokens: &Tokens, offset: TextSize) -> Option<&Token> {
    let to = tokens.partition_point(|token| token.end() <= offset);
    tokens
        .get(..to)
        .unwrap_or_default()
        .iter()
        .rev()
        .find(|token| !token.kind().is_trivia())
}

/// The first token from `offset` on that is not a comment or a line break inside brackets.
fn next(tokens: &Tokens, offset: TextSize) -> Option<&Token> {
    after(tokens, offset)
        .iter()
        .find(|token| !token.kind().is_trivia())
}
