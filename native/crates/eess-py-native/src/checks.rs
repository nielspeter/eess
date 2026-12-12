//! The forms Ruff's parser accepts and CPython refuses (finding 4127 of the eess-rust lab), checked
//! after a parse without errors (plan 0686, task 5). Each gives CPython's message at CPython's
//! position, as its recorded cases pin (`conformance/cases/py-parse/forms`).
//!
//! None walks expressions: a chain the parser builds in a loop (`a + b + …`) is as deep as it is
//! long, which the depth guard does not bound (finding 6225), so a walk over expressions could run
//! out of stack. The statement walk and the pattern walk recurse only where the parser did, through
//! its guard; the third check is a scan of the tokens.

use ruff_python_ast::statement_visitor::{StatementVisitor, walk_stmt};
use ruff_python_ast::token::{Token, TokenKind, Tokens};
use ruff_python_ast::{ModModule, Pattern, Stmt, StmtTry};
use ruff_text_size::{Ranged, TextSize};

/// A form CPython refuses: its message and where CPython reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Refused {
    pub message: &'static str,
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
            message: INVALID_SYNTAX,
            offset: comma.start(),
        })
    })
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
            message: TRY_WITHOUT_EXCEPT,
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
                    message: INVALID_SYNTAX,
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
